//! [`DataValidation`]: one data validation rule, checked and made into the
//! `dataValidation` element it is written as, either of SpreadsheetML itself
//! (ECMA-376-1:2016 §18.3.1.32) or of the x14 extension
//! ([MS-XLSX] §2.6.3).

mod element;
mod error;
mod formulas;
mod list;
mod rule;
mod spooled;

pub use error::{DataValidationError, ValidationText};
pub use rule::{Alert, AlertStyle, ListSource, Prompt, ValidationKind, ValidationRule};
pub use spooled::{DataValidations, DataValidationsWriter};
pub(in crate::sheet) use spooled::{LIMIT, URI};

use super::Sqref;
use super::follow::Mark;
use crate::formula::RuleFormulas;
use std::io::{self, Write};
use xlsx_graft_cell::DateSystem;

/// A data validation rule that can be written.
///
/// ```
/// use xlsx_graft_cell::DateSystem;
/// use xlsx_graft_write::sheet::{
///     Bound, CellRange, Comparison, DataValidation, Sqref, ValidationKind, ValidationRule,
/// };
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let rule = ValidationRule {
///     sqref: Sqref::from(CellRange::parse("B2:B9")?),
///     kind: ValidationKind::Whole(Comparison::GreaterThan(Bound::Integer(0))),
///     allow_blank: true,
///     prompt: None,
///     alert: None,
/// };
/// let validation = DataValidation::new(&rule, "Orders", DateSystem::Compatibility1900)?;
/// let mut xml = Vec::new();
/// validation.write(&mut xml, "")?;
/// assert_eq!(
///     String::from_utf8(xml)?,
///     r#"<dataValidation type="whole" operator="greaterThan" allowBlank="1" sqref="B2:B9"><formula1>0</formula1></dataValidation>"#
/// );
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataValidation {
    sqref: Sqref,
    /// The attributes other than `sqref`, in the order written.
    attributes: Vec<(&'static str, String)>,
    /// The formulas, `formula1` first, with their `_xHHHH_` escapes undone.
    formulas: Vec<String>,
    extension: bool,
    /// What [`added_after`](Self::added_after) gave.
    added: Option<Mark>,
}

impl DataValidation {
    /// Checks `rule`, a rule of the sheet `sheet` of a workbook that counts
    /// dates in `system`. A rule one of whose formulas names a sheet is
    /// written in the x14 extension
    /// ([`prepare_rule`](crate::formula::prepare_rule)); the values of a
    /// list never are.
    ///
    /// # Errors
    ///
    /// A [`DataValidationError`], the first of these that applies: for each
    /// bound of a comparison in turn its type (and, for the length of a text,
    /// its sign), then its value; a minimum above the maximum; for the values
    /// of a list, no value, then each value in turn, then their length; a
    /// formula; the prompt's title, the prompt, the alert's title and the
    /// alert, each for its length.
    pub fn new(
        rule: &ValidationRule,
        sheet: &str,
        system: DateSystem,
    ) -> Result<Self, DataValidationError> {
        let written = formulas::of(&rule.kind, sheet, system)?;
        rule.refuse_long_texts()?;
        let (formulas, extension) = match written.formulas {
            RuleFormulas::Plain(formulas) => (formulas, false),
            RuleFormulas::Extension(formulas) => (formulas, true),
        };
        let attributes = element::attributes(
            rule,
            written.type_name,
            written.operator,
            written.dropdown,
            extension,
        );
        Ok(Self {
            sqref: rule.sqref.clone(),
            attributes,
            formulas,
            extension,
            added: None,
        })
    }

    /// The same rule, its formulas written with the names the sheets have
    /// after `change_count` renames and deletes
    /// ([`StructureEdit::change_count`](crate::structure::StructureEdit::change_count)).
    /// A rule of the x14 extension that a [`SheetEdit`](super::SheetEdit) or
    /// a [`DataValidationsWriter`] takes then follows the renames and deletes
    /// made after those once `follow_sheet_changes` is given them: see
    /// [`SheetEdit::follow_sheet_changes`](super::SheetEdit::follow_sheet_changes).
    /// `line` is the number the caller knows the rule by, which
    /// [`WriteError::RuleFormulaTooLong`](crate::WriteError::RuleFormulaTooLong)
    /// holds. [`write`](Self::write) writes the formulas as they are.
    #[must_use]
    pub fn added_after(mut self, change_count: usize, line: u64) -> Self {
        self.added = Some(Mark { change_count, line });
        self
    }

    /// The cells the rule applies to.
    #[must_use]
    pub fn sqref(&self) -> &Sqref {
        &self.sqref
    }

    /// Whether the rule is written in the x14 extension.
    #[must_use]
    pub fn is_extension(&self) -> bool {
        self.extension
    }

    /// Writes the element: `dataValidation` of SpreadsheetML itself with
    /// `prefix` (the root's prefix and `:`, or `""`) before each element
    /// name, or `x14:dataValidation`, which `prefix` does not change and which
    /// needs the namespaces `x14` and `xm` declared around it.
    ///
    /// # Errors
    ///
    /// The error of `out`.
    pub fn write(&self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        self.write_marked(out, prefix, None)
    }

    /// As [`write`](Self::write), the formulas of the x14 extension between
    /// the marks that a [`Follower`](super::follow::Follower) reads: the element
    /// as it is held until the worksheet is written.
    pub(in crate::sheet) fn write_held(&self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        self.write_marked(out, prefix, self.added)
    }

    fn write_marked(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        mark: Option<Mark>,
    ) -> io::Result<()> {
        let sqref = self.sqref.to_string();
        if self.extension {
            element::write_extension(out, &self.attributes, &sqref, &self.formulas, mark)
        } else {
            element::write_plain(out, prefix, &self.attributes, sqref, &self.formulas)
        }
    }
}
