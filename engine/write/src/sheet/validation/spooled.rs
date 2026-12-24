//! [`DataValidationsWriter`] and [`DataValidations`]: the data validation
//! rules of a worksheet, added one at a time and held as XML until the
//! worksheet is written.

use super::DataValidation;
use crate::deflate::Spools;
use crate::error::WriteError;
use crate::sheet::element_spool::ElementSpool;
use std::io::Write;
use xlsx_graft_spool::SpoolFactory;

/// The most rules of one list: [MS-OI29500] §2.1.614 for SpreadsheetML
/// itself, [MS-XLSX] §2.6.3 for the x14 extension.
const LIMIT: usize = 65_534;

/// The `uri` of the `ext` that holds the x14 data validations.
const URI: &str = "{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}";
/// The namespace of the `x14` prefix.
const X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
/// The namespace of the `xm` prefix.
const XM: &str = "http://schemas.microsoft.com/office/excel/2006/main";

/// Collects the data validation rules of one worksheet, one at a time: each is
/// made into its XML when it is added, and held in memory until the XML of its
/// list would pass `spill_at` bytes, then in a spool behind an 8 KiB write
/// buffer. The list of SpreadsheetML itself and the list of the x14 extension
/// each have `spill_at` and at most 65,534 rules.
///
/// Whether two rules apply to the same cell is not checked.
///
/// ```
/// use xlsx_graft_cell::DateSystem;
/// use xlsx_graft_spool::MemorySpools;
/// use xlsx_graft_write::sheet::{
///     CellRange, DataValidation, DataValidationsWriter, ListSource, Sqref, ValidationKind,
///     ValidationRule,
/// };
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let rule = ValidationRule {
///     sqref: Sqref::from(CellRange::parse("A1")?),
///     kind: ValidationKind::List {
///         source: ListSource::Values(vec!["a".to_owned(), "b".to_owned()]),
///         dropdown: true,
///     },
///     allow_blank: false,
///     prompt: None,
///     alert: None,
/// };
/// let mut spools = MemorySpools;
/// let mut writer = DataValidationsWriter::new(&mut spools, 1 << 20);
/// writer.push(&DataValidation::new(&rule, "Sheet1", DateSystem::Compatibility1900)?)?;
/// let mut xml = Vec::new();
/// writer.finish().write(&mut xml)?;
/// assert_eq!(
///     String::from_utf8(xml)?,
///     r#"<dataValidations count="1"><dataValidation type="list" sqref="A1"><formula1>"a,b"</formula1></dataValidation></dataValidations>"#
/// );
/// # Ok(())
/// # }
/// ```
pub struct DataValidationsWriter<'a> {
    spools: Spools<'a>,
    spill_at: u64,
    plain: ElementSpool,
    extension: ElementSpool,
}

impl<'a> DataValidationsWriter<'a> {
    /// A writer with no rule.
    pub fn new(spools: &'a mut dyn SpoolFactory, spill_at: u64) -> Self {
        Self::from_spools(Spools::Borrowed(spools), spill_at)
    }

    /// As [`new`](Self::new), but the writer owns `spools`.
    pub fn with_spools(spools: Box<dyn SpoolFactory + 'a>, spill_at: u64) -> Self {
        Self::from_spools(Spools::Owned(spools), spill_at)
    }

    fn from_spools(spools: Spools<'a>, spill_at: u64) -> Self {
        Self {
            spools,
            spill_at,
            plain: ElementSpool::new(),
            extension: ElementSpool::new(),
        }
    }

    /// Adds `validation`, to the list of SpreadsheetML itself or to that of
    /// the x14 extension as [`DataValidation::is_extension`] says.
    ///
    /// # Errors
    ///
    /// [`WriteError::TooManyDataValidations`] for a 65,535th rule of one list
    /// (the other list still takes rules), and [`WriteError::Spool`] when the
    /// scratch storage fails. The rule is not added after either.
    pub fn push(&mut self, validation: &DataValidation) -> Result<(), WriteError> {
        let list = if validation.is_extension() {
            &mut self.extension
        } else {
            &mut self.plain
        };
        if list.count() >= LIMIT {
            return Err(WriteError::TooManyDataValidations { limit: LIMIT });
        }
        let mut element = Vec::new();
        validation.write(&mut element, "")?;
        list.push(&element, self.spools.factory(), self.spill_at)
    }

    /// The rules added.
    #[must_use]
    pub fn finish(self) -> DataValidations {
        DataValidations {
            plain: self.plain,
            extension: self.extension,
        }
    }
}

/// The data validation rules of one worksheet, ready to write.
#[derive(Debug)]
pub struct DataValidations {
    plain: ElementSpool,
    extension: ElementSpool,
}

impl DataValidations {
    /// Writes `<dataValidations count="n">` with the rules of SpreadsheetML
    /// itself, in the order added and with no prefix; nothing when there is
    /// none. Every call writes the same bytes.
    ///
    /// # Errors
    ///
    /// [`WriteError::Spool`] when the scratch storage cannot be read, and
    /// [`WriteError::Io`] when writing to `out` fails.
    pub fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        write_list(&mut self.plain, out, "")
    }

    /// Writes the `<ext>` of the x14 extension, with its
    /// `x14:dataValidations`, to be written inside the worksheet's `extLst`;
    /// nothing when no rule is in the extension. Every call writes the same
    /// bytes.
    ///
    /// # Errors
    ///
    /// As [`write`](Self::write).
    pub fn write_extension(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        if self.extension.count() == 0 {
            return Ok(());
        }
        write!(
            out,
            r#"<ext uri="{URI}" xmlns:x14="{X14}" xmlns:xm="{XM}">"#
        )?;
        write_list(&mut self.extension, out, "x14:")?;
        out.write_all(b"</ext>")?;
        Ok(())
    }

    /// Whether a rule is written in the x14 extension.
    pub(crate) fn has_extension(&self) -> bool {
        self.extension.count() > 0
    }
}

/// Writes the `dataValidations` of `list`, `prefix` before its name; nothing
/// for an empty list.
fn write_list(
    list: &mut ElementSpool,
    out: &mut dyn Write,
    prefix: &str,
) -> Result<(), WriteError> {
    if list.count() == 0 {
        return Ok(());
    }
    write!(out, r#"<{prefix}dataValidations count="{}">"#, list.count())?;
    list.write_to(out)?;
    write!(out, "</{prefix}dataValidations>")?;
    Ok(())
}
