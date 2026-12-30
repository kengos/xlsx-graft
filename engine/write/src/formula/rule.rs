//! [`prepare_rule`]: the formulas of one data validation or conditional
//! format rule, made into the texts a workbook stores and the place they go,
//! or refused.
//!
//! A rule formula goes either into an element of SpreadsheetML itself
//! (`formula1`, `formula2`, `formula`, `cfvo@val`), whose formulas name no
//! sheet, or into the x14 extension (`xm:f`), whose cell references all name
//! one. The formulas of one rule go to the same place.
//!
//! # The checks
//!
//! First each formula in turn is checked:
//!
//! 1. an empty formula, or whitespace alone ([`RuleFormulaError::Empty`]);
//! 2. what [`prepare`] refuses ([`RuleFormulaError::Formula`]);
//! 3. another workbook or a DDE link;
//! 4. a range of sheets (`Sheet1:Sheet3!A1`);
//! 5. a structured reference;
//! 6. an array constant;
//! 7. the union operator, a `,` outside the arguments of a function;
//! 8. the intersection operator, whitespace between two values;
//! 9. a `!` that ends no sheet name, has whitespace directly before it, or
//!    is not followed directly by a reference, a name or `#REF!` (`!A1`,
//!    `Sheet1 !A1`, `Sheet1! A1`, `Sheet1!(A1)`). A call right after the
//!    sheet name whose `(` is never closed (`Sheet1!SUM(A1`) and a name with
//!    a function prefix and no `(` after it (`Sheet1!_xlfn.X`) are refused
//!    here too; no other unclosed parenthesis is;
//! 10. a sheet name in a threshold ([`RuleUse::FormatThreshold`]).
//!
//! When no formula of the rule names a sheet, the answer is
//! [`RuleFormulas::Plain`]. When one names a sheet, the rule's own sheet
//! included, each formula in turn, one that names no sheet too, is checked
//! further:
//!
//! 11. a data validation formula that names a LET or LAMBDA parameter;
//! 12. columns or rows written with whitespace around the `:` (`A :C`,
//!     `1 : 3`), and a `:`, outside the arguments of a function, other than
//!     the one of columns (`A:C`), of rows (`1:3`) or between the two cells
//!     of a range (`A1:B2`), with no whitespace (the second `:` of
//!     `A1:B2:C3` is refused);
//! 13. a list formula that uses cells and is not one reference with a sheet
//!     name alone (`Lists!Items+A1`), judged with the rule's sheet named;
//! 14. another data validation formula, or a conditional format formula,
//!     that is, parentheses around it aside, a range of cells, columns or
//!     rows with a sheet name in front and nothing else, the rule's sheet
//!     named where the formula names none;
//! 15. a sheet name, the rule's sheet added, that would be read otherwise
//!     when written without quotes: a `:` in front of it then joins it into
//!     a range of sheets (`Items:'Beta'!A1`, `Items:A1` of a rule that names
//!     another sheet; [`RuleFormulaError::RangeOperator`]), or it is read as
//!     one word or number with the name or number directly before it
//!     (`X'Beta'!A1`; [`RuleFormulaError::StrayBang`]);
//! 16. the length, past [`MAX_FORMULA_UNITS`](super::MAX_FORMULA_UNITS)
//!     UTF-16 code units once the rule's sheet is named
//!     ([`FormulaError::TooLong`](super::FormulaError::TooLong)).
//!
//! The answer is then [`RuleFormulas::Extension`]: the rule's sheet is put in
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
use thiserror::Error;
use xlsx_graft_formula::{A1References, Formula, TokenKind, a1_references, analyze};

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

/// The formulas of one rule that can be written, and where: all of them in
/// the same place.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuleFormulas {
    /// For the elements of SpreadsheetML itself: `formula1` and `formula2`
    /// of `<dataValidation>`, `formula` of `<cfRule>` and `val` of `<cfvo>`.
    /// No formula names a sheet. The texts are in the order given.
    Plain(Vec<String>),
    /// For `xm:f` in the x14 extension: at least one formula names a sheet,
    /// and every cell reference of every formula names one. The texts are in
    /// the order given.
    Extension(Vec<String>),
}

/// The first formula of a rule that [`prepare_rule`] refuses, and why.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the formula at index {index} of the rule is refused: {error}")]
#[non_exhaustive]
pub struct RuleFormulaRefused {
    /// The position of the formula among those given, from 0.
    pub index: usize,
    /// Why it is refused.
    pub error: RuleFormulaError,
}

/// Prepares `formulas`, each written as [`prepare`] takes it, for one rule of
/// the sheet `sheet` that uses them as `used`. The texts returned have their
/// `_xHHHH_` escapes undone: the writer makes them. `sheet` is not checked,
/// and no sheet a formula names is looked for in a workbook.
///
/// # Errors
///
/// A [`RuleFormulaRefused`]: checks 1 to 10 of the module's list are made on
/// each formula in turn, then, when a formula names a sheet, checks 11 to 16
/// on each formula in turn, and the first refusal is returned.
pub fn prepare_rule(
    formulas: &[&str],
    sheet: &str,
    used: RuleUse,
) -> Result<RuleFormulas, RuleFormulaRefused> {
    let at = |index: usize| move |error| RuleFormulaRefused { index, error };
    let checked = (formulas.iter().enumerate())
        .map(|(index, formula)| check(formula, used).map_err(at(index)))
        .collect::<Result<Vec<_>, _>>()?;
    if checked.iter().all(|one| !one.names_sheet()) {
        let texts = checked.into_iter().map(|one| one.text);
        return Ok(RuleFormulas::Plain(texts.collect()));
    }
    (checked.iter().enumerate())
        .map(|(index, one)| one.extend(sheet, used).map_err(at(index)))
        .collect::<Result<_, _>>()
        .map(RuleFormulas::Extension)
}

/// One formula that passed checks 1 to 10 of the module's list.
struct Checked {
    /// The text [`prepare`] returns.
    text: String,
    /// The reading of `text` with its `_xHHHH_` escapes made.
    read: Formula,
    /// The references of `read`.
    refs: A1References,
}

/// Reads `formula` and makes checks 1 to 10 of the module's list.
fn check(formula: &str, used: RuleUse) -> Result<Checked, RuleFormulaError> {
    let mut tokens = analyze(&escaped(formula)).tokens.into_iter();
    if tokens.all(|token| token.kind == TokenKind::Whitespace) {
        return Err(RuleFormulaError::Empty);
    }
    let prepared = prepare(formula).map_err(RuleFormulaError::Formula)?;
    let read = analyze(&escaped(&prepared.text));
    let refs = a1_references(&read);
    forms::refuse_forms(&read, &refs)?;
    let checked = Checked {
        text: prepared.text,
        read,
        refs,
    };
    if used == RuleUse::FormatThreshold && checked.names_sheet() {
        return Err(RuleFormulaError::ThresholdOtherSheet);
    }
    Ok(checked)
}

impl Checked {
    /// Whether the formula holds a sheet name.
    fn names_sheet(&self) -> bool {
        !self.read.facts.sheet_prefixes.is_empty()
    }

    /// Makes checks 11 to 16 of the module's list and returns the text written
    /// in the x14 extension.
    fn extend(&self, sheet: &str, used: RuleUse) -> Result<String, RuleFormulaError> {
        extension::refuse_extension(&self.read, &self.refs, used)?;
        extension::probe::refuse_unstable(&self.read, &self.refs)?;
        let text = extension::with_sheet(&self.read, &self.refs, sheet, used);
        extension::refuse_length(&text)?;
        Ok(text)
    }
}

#[cfg(test)]
mod tests;
