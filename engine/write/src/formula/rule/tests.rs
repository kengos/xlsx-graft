//! Tests for `prepare_rule`, each calling it: this file holds what every
//! case uses, what `prepare` refuses, the formulas that name no sheet and the
//! sentence of each error, `forms` holds the forms no rule formula takes, and
//! `extension` holds the formulas that name a sheet.

mod extension;
mod forms;

use super::{RuleFormula, RuleFormulaError, RuleUse, prepare_rule};
use crate::formula::FormulaError;

/// Every place a rule formula is used.
const EVERY_USE: [RuleUse; 4] = [
    RuleUse::ListSource,
    RuleUse::ValidationFormula,
    RuleUse::FormatFormula,
    RuleUse::FormatThreshold,
];

/// The answer for a formula written as `text` in the elements of
/// SpreadsheetML itself.
fn plain(text: &str) -> Result<RuleFormula, RuleFormulaError> {
    Ok(RuleFormula::Plain(text.to_owned()))
}

/// The answer for a formula written as `text` in the x14 extension.
fn extension(text: &str) -> Result<RuleFormula, RuleFormulaError> {
    Ok(RuleFormula::Extension(text.to_owned()))
}

#[test]
fn a_formula_that_names_no_sheet_is_written_as_prepared() {
    for (formula, written) in [
        ("$H2=\"Closed\"", "$H2=\"Closed\""),
        ("COUNTIF($H:$H,H2)=1", "COUNTIF($H:$H,H2)=1"),
        ("A1:B2", "A1:B2"),
        ("ListItems", "ListItems"),
        ("XLOOKUP(A1,B:B,C:C)", "_xlfn.XLOOKUP(A1,B:B,C:C)"),
        ("LET(x,A1,x)", "_xlfn.LET(_xlpm.x,A1,_xlpm.x)"),
        ("A1:INDEX(A:A,3)", "A1:INDEX(A:A,3)"),
        ("\"Lists!A1 {1} _x0041_\"", "\"Lists!A1 {1} _x0041_\""),
    ] {
        for used in EVERY_USE {
            assert_eq!(
                prepare_rule(formula, "Orders", used),
                plain(written),
                "{formula} {used:?}"
            );
        }
    }
}

#[test]
fn what_prepare_refuses_is_refused_with_its_error() {
    for (formula, error) in [
        ("=A1", FormulaError::LeadingEquals),
        ("A1#", FormulaError::SpillOperator),
        ("Lists!A1+@B1", FormulaError::ImplicitIntersection),
    ] {
        assert_eq!(
            prepare_rule(formula, "Orders", RuleUse::FormatFormula),
            Err(RuleFormulaError::Formula(error)),
            "{formula}"
        );
    }
}

#[test]
fn each_error_says_why_the_formula_is_refused() {
    for (formula, used, said) in [
        (
            "=A1",
            RuleUse::FormatFormula,
            "the formula starts with '=', which a workbook does not store: write it without the '='",
        ),
        (
            "[1]Sheet1!A1",
            RuleUse::FormatFormula,
            "the formula of a rule cannot refer to another workbook or hold a DDE link",
        ),
        (
            "Sheet1:Sheet3!A1",
            RuleUse::FormatFormula,
            "the formula of a rule cannot refer to a range of sheets (Sheet1:Sheet3!A1)",
        ),
        (
            "Table1[a]",
            RuleUse::FormatFormula,
            "the formula of a rule cannot hold a structured reference (Table1[a])",
        ),
        (
            "{1,2}",
            RuleUse::FormatFormula,
            "the formula of a rule cannot hold an array constant ({1,2})",
        ),
        (
            "A1,B1",
            RuleUse::FormatFormula,
            "the formula of a rule cannot hold the union operator ',' outside the arguments of a function",
        ),
        (
            "A1 B1",
            RuleUse::FormatFormula,
            "the formula of a rule cannot hold the intersection operator, whitespace between two values",
        ),
        (
            "!A1",
            RuleUse::FormatFormula,
            "the formula holds a '!' that ends no sheet name, has whitespace directly before it, or is not followed directly by a reference, a name or #REF!",
        ),
        (
            "Orders!A1",
            RuleUse::FormatThreshold,
            "a threshold of a color scale, data bar or icon set has a formula that names a sheet, the rule's own sheet included; the engine does not write such a threshold",
        ),
        (
            "LET(x,Orders!A1,x)",
            RuleUse::ValidationFormula,
            "a data validation formula that names a sheet, the rule's own sheet included, cannot name a LET or LAMBDA parameter",
        ),
        (
            "Orders!A1:Orders!B2",
            RuleUse::FormatFormula,
            "in a rule formula that names a sheet, the rule's own sheet included, columns or rows cannot have whitespace around their ':', and a ':' outside the arguments of a function must join, with no whitespace around it, the two cells of one range or two columns or rows",
        ),
        (
            "Orders!A1+1",
            RuleUse::ListSource,
            "a list formula that names a sheet, the rule's own sheet included, and uses cells must be one reference alone",
        ),
        (
            "Orders!A1:B2",
            RuleUse::FormatFormula,
            "the formula of a rule that names a sheet, the rule's own sheet included, cannot be a range alone",
        ),
    ] {
        let answer = prepare_rule(formula, "Orders", used).map_err(|error| error.to_string());
        assert_eq!(answer, Err(said.to_owned()), "{formula}");
    }
}
