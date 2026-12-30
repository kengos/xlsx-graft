//! [`DataValidationsWriter`] and [`DataValidations`]: the data validation
//! rules of a worksheet, added one at a time and held as XML until the
//! worksheet is written.

use super::DataValidation;
use crate::deflate::Spools;
use crate::error::WriteError;
use crate::sheet::SheetError;
use crate::sheet::element_spool::ElementSpool;
use crate::sheet::follow::Follower;
use crate::sheet::rule_ranges::RuleRanges;
use crate::sheet::x14::open_ext;
use crate::structure::SheetChanges;
use std::io::Write;
use xlsx_graft_spool::SpoolFactory;

/// The most rules of one list: [MS-OI29500] §2.1.614 for SpreadsheetML
/// itself, [MS-XLSX] §2.6.3 for the x14 extension.
pub(in crate::sheet) const LIMIT: usize = 65_534;

/// The `uri` of the `ext` that holds the x14 data validations.
pub(in crate::sheet) const URI: &str = "{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}";
/// Collects the data validation rules of one worksheet, one at a time: each is
/// made into its XML when it is added, and held in memory until the XML of its
/// list would pass `spill_at` bytes, then in a spool behind an 8 KiB write
/// buffer. The list of SpreadsheetML itself and the list of the x14 extension
/// each have their own `spill_at`, at most 65,534 rules, and at most 262,144
/// ranges in those rules.
///
/// A cell takes one rule: a rule that shares a cell with a rule added before,
/// of either list, is refused. The ranges of one rule may share cells.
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
    /// The ranges of the rules added to `plain`.
    plain_ranges: RuleRanges,
    /// The ranges of the rules added to `extension`.
    extension_ranges: RuleRanges,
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
            plain_ranges: RuleRanges::default(),
            extension_ranges: RuleRanges::default(),
        }
    }

    /// Adds `validation`, to the list of SpreadsheetML itself or to that of
    /// the x14 extension as [`DataValidation::is_extension`] says.
    ///
    /// # Errors
    ///
    /// [`WriteError::TooManyDataValidations`] for a 65,535th rule of one list
    /// (the other list still takes rules), [`WriteError::Sheet`] with a
    /// [`SheetError::RuleRangesTooMany`] when the ranges of the rules of the
    /// list would be more than 262,144, or with a
    /// [`SheetError::DataValidationOverlap`] when `validation` shares a cell
    /// with a rule added before, and [`WriteError::Spool`] when the scratch
    /// storage fails. The rule is not added after any of these.
    ///
    /// The ranges held are searched with an index, so most calls compare few of
    /// them. At worst (many held ranges lie around the ranges of `validation`
    /// without sharing a cell with them) every range of `validation` is
    /// compared with every range held, at most 262,144 in each list.
    pub fn push(&mut self, validation: &DataValidation) -> Result<(), WriteError> {
        let (list, held, other) = if validation.is_extension() {
            (
                &mut self.extension,
                &mut self.extension_ranges,
                &mut self.plain_ranges,
            )
        } else {
            (
                &mut self.plain,
                &mut self.plain_ranges,
                &mut self.extension_ranges,
            )
        };
        if list.count() >= LIMIT {
            return Err(WriteError::TooManyDataValidations { limit: LIMIT });
        }
        let ranges = validation.sqref().ranges();
        if !held.room(ranges.len()) {
            return Err(SheetError::RuleRangesTooMany {
                limit: RuleRanges::LIMIT,
            }
            .into());
        }
        let overlap = held.overlap(ranges);
        if let Some((range, other)) = overlap.or_else(|| other.overlap(ranges)) {
            return Err(SheetError::DataValidationOverlap { range, other }.into());
        }
        let mut element = Vec::new();
        validation.write_held(&mut element, "")?;
        list.push(&element, self.spools.factory(), self.spill_at)?;
        held.push(validation.sqref());
        Ok(())
    }

    /// The rules added.
    #[must_use]
    pub fn finish(self) -> DataValidations {
        DataValidations {
            plain: self.plain,
            extension: self.extension,
            changes: None,
        }
    }
}

/// The data validation rules of one worksheet, ready to write.
#[derive(Debug)]
pub struct DataValidations {
    plain: ElementSpool,
    extension: ElementSpool,
    changes: Option<SheetChanges>,
}

impl DataValidations {
    /// Has [`write_extension`](Self::write_extension) write each formula
    /// with the renames and deletes of `changes` that were made after its
    /// rule was added ([`DataValidation::added_after`]): a rename writes the
    /// new name, a delete `#REF!`, as
    /// [`StructureEdit::apply`](crate::structure::StructureEdit::apply) does
    /// for the formulas of the workbook. A rule given no `added_after` is
    /// written as it is. A `#REF!` written into a rule asks for no recalculation.
    pub fn follow_sheet_changes(&mut self, changes: SheetChanges) {
        self.changes = Some(changes);
    }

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
    /// As [`write`](Self::write), and [`WriteError::RuleFormulaTooLong`] when
    /// a formula with the renames and deletes of
    /// [`follow_sheet_changes`](Self::follow_sheet_changes) applied is longer
    /// than 8,192 UTF-16 code units.
    pub fn write_extension(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        if self.extension.count() == 0 {
            return Ok(());
        }
        open_ext(out, "", URI)?;
        let mut follower = Follower::new(out, self.changes.as_ref());
        let written = write_list(&mut self.extension, &mut follower, "x14:");
        follower.finish(written)?;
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
