//! [`prepare_rule`]: the formula of a data validation or conditional format
//! rule, made into the text a workbook stores and the place it goes, or
//! refused.
//!
//! A rule formula goes either into an element of SpreadsheetML itself
//! (`formula1`, `formula2`, `formula`, `cfvo@val`), whose formulas name no
//! sheet, or into the x14 extension (`xm:f`), whose cell references all name
//! one.
//!
//! # The checks
//!
//! They run in this order and the first one that refuses gives the error.
//!
//! In every formula:
//!
//! 1. what [`prepare`] refuses ([`RuleFormulaError::Formula`]);
//! 2. another workbook or a DDE link;
//! 3. a range of sheets (`Sheet1:Sheet3!A1`);
//! 4. a structured reference;
//! 5. an array constant;
//! 6. the union operator, a `,` outside the arguments of a function;
//! 7. the intersection operator, whitespace between two values;
//! 8. a `!` that ends no sheet name, has whitespace directly before it, or
//!    is not followed directly by a reference, a name or `#REF!` (`!A1`,
//!    `Sheet1 !A1`, `Sheet1! A1`, `Sheet1!(A1)`).
//!
//! A formula that names no sheet is then [`RuleFormula::Plain`]. In one that
//! names a sheet, the rule's own sheet included:
//!
//! 9. a threshold ([`RuleUse::FormatThreshold`]) is refused;
//! 10. a data validation formula that names a LET or LAMBDA parameter;
//! 11. columns or rows written with whitespace around the `:` (`A :C`,
//!     `1 : 3`), and a `:`, outside the arguments of a function, other than
//!     the one of columns (`A:C`), of rows (`1:3`) or between the two cells
//!     of a range (`A1:B2`), with no whitespace (the second `:` of
//!     `A1:B2:C3` is refused);
//! 12. a list formula that uses cells and is not one reference with a sheet
//!     name alone (`Lists!Items+A1`);
//! 13. another data validation formula, or a conditional format formula,
//!     that is, parentheses around it aside, a range of cells, columns or
//!     rows with a sheet name in front and nothing else;
//! 14. the length, past [`MAX_FORMULA_UNITS`](super::MAX_FORMULA_UNITS)
//!     UTF-16 code units once the rule's sheet is named
//!     ([`FormulaError::TooLong`](super::FormulaError::TooLong)).
//!
//! The formula is then [`RuleFormula::Extension`]: the rule's sheet is put in
//! front of each reference to cells, columns or rows that has no sheet name,
//! once for a range of two cells (`A1:B2`), and a list formula is written
//! without the whitespace before and after it.
//!
//! # Sources
//!
//! [MS-OI29500] §3.2.3.1.2 (conditional formatting formulas), §3.2.3.1.3
//! (data validation formulas) and §2.1.596 (`cfvo@val` follows the grammar
//! of the former); [MS-XLSX] §2.2.2 (formulas) and §2.6.4
//! (CT_DataValidationFormula), with CT_CfRule and CT_Cfvo.

mod error;
mod extension;
mod forms;
mod tokens;

pub use error::RuleFormulaError;

use super::prepare;
use crate::xstring::escaped;
use xlsx_graft_formula::{A1References, Formula, a1_references, analyze};

/// Where the formula of a rule is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuleUse {
    /// The `formula1` of a data validation of type `list`.
    ListSource,
    /// A formula of a data validation of another type.
    ValidationFormula,
    /// A formula of a conditional format rule.
    FormatFormula,
    /// A threshold (`cfvo`) of a color scale, data bar or icon set.
    FormatThreshold,
}

/// A rule formula that can be written, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuleFormula {
    /// For the elements of SpreadsheetML itself: `formula1` and `formula2`
    /// of `<dataValidation>`, `formula` of `<cfRule>` and `val` of `<cfvo>`.
    Plain(String),
    /// For `xm:f` in the x14 extension.
    Extension(String),
}

/// Prepares `formula`, written as [`prepare`] takes it, for a rule of the
/// sheet `sheet` that uses it as `used`. The text returned has its `_xHHHH_`
/// escapes undone: the writer makes them. `sheet` is not checked, and no
/// sheet the formula names is looked for in a workbook.
///
/// # Errors
///
/// A [`RuleFormulaError`], from the first check of the module's list that
/// refuses `formula`.
pub fn prepare_rule(
    formula: &str,
    sheet: &str,
    used: RuleUse,
) -> Result<RuleFormula, RuleFormulaError> {
    let checked = check(formula)?;
    if checked.read.facts.sheet_prefixes.is_empty() {
        return Ok(RuleFormula::Plain(checked.text));
    }
    checked.extend(sheet, used).map(RuleFormula::Extension)
}

/// One formula that passed the checks made in every formula.
struct Checked {
    /// The text [`prepare`] returns.
    text: String,
    /// The reading of `text` with its `_xHHHH_` escapes made.
    read: Formula,
    /// The references of `read`.
    refs: A1References,
}

/// Reads `formula` and makes checks 1 to 8 of the module's list.
fn check(formula: &str) -> Result<Checked, RuleFormulaError> {
    let prepared = prepare(formula).map_err(RuleFormulaError::Formula)?;
    let read = analyze(&escaped(&prepared.text));
    let refs = a1_references(&read);
    forms::refuse_forms(&read, &refs)?;
    Ok(Checked {
        text: prepared.text,
        read,
        refs,
    })
}

impl Checked {
    /// Makes checks 9 to 14 of the module's list and returns the text written
    /// in the x14 extension.
    fn extend(&self, sheet: &str, used: RuleUse) -> Result<String, RuleFormulaError> {
        extension::refuse_extension(&self.read, &self.refs, used)?;
        let text = extension::with_sheet(&self.read, &self.refs, sheet, used);
        extension::refuse_length(&text)?;
        Ok(text)
    }
}

#[cfg(test)]
mod tests;
