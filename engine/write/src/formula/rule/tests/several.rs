//! Rules of no, one or two formulas: all the formulas of a rule are written in
//! the same place, and the position of the formula refused.

use super::{EVERY_USE, FormulaError, RuleFormulaError, RuleUse};
use crate::formula::rule::{RuleFormulaRefused, RuleFormulas, prepare_rule};

/// The answer for `formulas` of a rule of the sheet `Orders`.
fn ask(formulas: &[&str], used: RuleUse) -> Result<RuleFormulas, RuleFormulaRefused> {
    prepare_rule(formulas, "Orders", used)
}

fn owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|&text| text.to_owned()).collect()
}

fn refused(index: usize, error: RuleFormulaError) -> Result<RuleFormulas, RuleFormulaRefused> {
    Err(RuleFormulaRefused { index, error })
}

#[test]
fn formulas_that_name_no_sheet_are_all_plain_in_the_order_given() {
    assert_eq!(
        ask(&["$A1", "XLOOKUP(A1,B:B,C:C)"], RuleUse::ValidationFormula),
        Ok(RuleFormulas::Plain(owned(&[
            "$A1",
            "_xlfn.XLOOKUP(A1,B:B,C:C)"
        ])))
    );
    assert_eq!(
        ask(&[], RuleUse::ValidationFormula),
        Ok(RuleFormulas::Plain(Vec::new()))
    );
}

#[test]
fn one_formula_that_names_a_sheet_puts_every_formula_in_the_extension() {
    for (formulas, written) in [
        (["1", "Lists!$A$1"], ["1", "Lists!$A$1"]),
        (["$A1", "Lists!$A$1"], ["Orders!$A1", "Lists!$A$1"]),
        (["Lists!$A$1", "$A1"], ["Lists!$A$1", "Orders!$A1"]),
        (["Lists!$A$1", "Lists!$A$2"], ["Lists!$A$1", "Lists!$A$2"]),
    ] {
        assert_eq!(
            ask(&formulas, RuleUse::ValidationFormula),
            Ok(RuleFormulas::Extension(owned(&written))),
            "{formulas:?}"
        );
    }
}

#[test]
fn a_formula_that_names_no_sheet_is_checked_as_one_that_does() {
    assert_eq!(
        ask(&["Lists!A1", "A1:B2"], RuleUse::ValidationFormula),
        refused(1, RuleFormulaError::OtherSheetRange)
    );
    assert_eq!(
        ask(&["LET(x,A1,x)", "Lists!A1"], RuleUse::ValidationFormula),
        refused(0, RuleFormulaError::LambdaParameter)
    );
}

#[test]
fn a_list_that_is_one_reference_with_no_sheet_takes_the_rule_sheet() {
    assert_eq!(
        ask(&[" A1 ", "Lists!A1"], RuleUse::ListSource),
        Ok(RuleFormulas::Extension(owned(&["Orders!A1", "Lists!A1"])))
    );
    assert_eq!(
        ask(&["Lists!A1", "A1+1"], RuleUse::ListSource),
        refused(1, RuleFormulaError::ListNotReference)
    );
}

#[test]
fn the_position_of_the_formula_refused_is_returned() {
    assert_eq!(
        ask(&["1", "{1}"], RuleUse::ValidationFormula),
        refused(1, RuleFormulaError::ArrayConstant)
    );
    assert_eq!(
        ask(&["1", "=1"], RuleUse::ValidationFormula),
        refused(1, RuleFormulaError::Formula(FormulaError::LeadingEquals))
    );
    assert_eq!(
        ask(&["$A$1", "Lists!$A$1"], RuleUse::FormatThreshold),
        refused(1, RuleFormulaError::ThresholdOtherSheet)
    );
}

#[test]
fn a_formula_that_is_empty_or_whitespace_alone_is_refused() {
    for formula in ["", "  ", " \r\n"] {
        for used in EVERY_USE {
            assert_eq!(
                ask(&[formula], used),
                refused(0, RuleFormulaError::Empty),
                "{formula:?} {used:?}"
            );
        }
    }
    for (formulas, index) in [
        (["1", ""], 1),
        (["Lists!$A$1", " "], 1),
        (["", "Lists!$A$1"], 0),
    ] {
        assert_eq!(
            ask(&formulas, RuleUse::ValidationFormula),
            refused(index, RuleFormulaError::Empty),
            "{formulas:?}"
        );
    }
    assert_eq!(
        ask(&["\"\""], RuleUse::ValidationFormula),
        Ok(RuleFormulas::Plain(owned(&["\"\""])))
    );
}

#[test]
fn a_name_written_like_an_escape_of_a_space_is_no_empty_formula() {
    assert_eq!(
        ask(&["_x0020_"], RuleUse::ValidationFormula),
        Ok(RuleFormulas::Plain(owned(&["_x0020_"])))
    );
    assert_eq!(
        ask(&["_x0020_", "Lists!A1"], RuleUse::ValidationFormula),
        Ok(RuleFormulas::Extension(owned(&["_x0020_", "Lists!A1"])))
    );
}

#[test]
fn every_formula_is_read_before_the_checks_of_the_extension() {
    assert_eq!(
        ask(&["Lists!A1:A5", "{1}"], RuleUse::ValidationFormula),
        refused(1, RuleFormulaError::ArrayConstant)
    );
}

#[test]
fn the_length_of_each_formula_is_counted_after_the_sheet_names_are_added() {
    // `B1&"…"` is 5 units and the string; `Orders!` adds 7.
    let over = format!("B1&\"{}\"", "a".repeat(8_181));
    assert_eq!(
        ask(&["Lists!A1", &over], RuleUse::ValidationFormula),
        refused(
            1,
            RuleFormulaError::Formula(FormulaError::TooLong { units: 8_193 })
        )
    );
}

#[test]
fn a_number_is_returned_as_written() {
    let numbers = ["-5", "1E+21", "1.5E-8", "0.5625", "46023"];
    for number in numbers {
        assert_eq!(
            ask(&[number, "Lists!A1"], RuleUse::ValidationFormula),
            Ok(RuleFormulas::Extension(owned(&[number, "Lists!A1"]))),
            "{number}"
        );
        assert_eq!(
            ask(&[number], RuleUse::ValidationFormula),
            Ok(RuleFormulas::Plain(owned(&[number]))),
            "{number}"
        );
    }
}

#[test]
fn the_refusal_says_the_position_and_why() {
    let refusal = ask(&["1", "{1}"], RuleUse::ValidationFormula).map_err(|error| error.to_string());
    assert_eq!(
        refusal,
        Err("the formula at index 1 of the rule is refused: the formula of a rule cannot hold an array constant ({1,2})".to_owned())
    );
}
