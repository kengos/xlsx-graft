//! Properties of `prepare_rule` on generated formulas that name a sheet:
//!
//! - the text returned names the sheets the formula was built to name, the
//!   rule's sheet where a reference had none, and no range of sheets;
//! - `prepare_rule` returns the text it returned unchanged.

use super::super::{RuleFormulas, RuleUse, prepare_rule};
use crate::tests::rule_formulas::{Generated, generated};
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;
use xlsx_graft_formula::analyze;

const USES: [RuleUse; 2] = [RuleUse::ValidationFormula, RuleUse::FormatFormula];

/// The text written in the x14 extension, `None` when the formula is refused
/// or names no sheet.
fn extended(formula: &str, used: RuleUse) -> Option<String> {
    match prepare_rule(&[formula], "Orders", used) {
        Ok(RuleFormulas::Extension(texts)) => Some(texts.concat()),
        _ => None,
    }
}

/// The sheets of the sheet prefixes of `text`; a range of sheets is written
/// `first..last`, which no sheet is named.
fn sheets(text: &str) -> Vec<String> {
    (analyze(text).facts.sheet_prefixes.into_iter())
        .map(|prefix| match prefix.last {
            Some(last) => format!("{}..{last}", prefix.first),
            None => prefix.first,
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn the_text_of_a_rule_names_the_sheets_the_formula_was_built_to_name(
        formula in generated(),
        used in proptest::sample::select(&USES[..]),
    ) {
        let (written, expected) = formula.render("Orders");
        let answer = prepare_rule(&[&written], "Orders", used);
        if formula.names_sheet() {
            let plain = matches!(answer, Ok(RuleFormulas::Plain(_)));
            prop_assert!(!plain, "{} names a sheet", written);
        }
        if let Some(text) = extended(&written, used) {
            prop_assert_eq!(sheets(&text), expected, "{} -> {}", written, text);
            prop_assert_eq!(extended(&text, used), Some(text.clone()), "{}", written);
        }
    }
}

/// How many of `count` formulas of [`generated`] are written in the x14
/// extension, the same every run.
fn accepted(count: usize) -> usize {
    let mut runner = TestRunner::deterministic();
    (0..count)
        .filter(|_| {
            let formula: Generated = generated().new_tree(&mut runner).unwrap().current();
            let (written, _) = formula.render("Orders");
            extended(&written, RuleUse::ValidationFormula).is_some()
        })
        .count()
}

#[test]
fn enough_of_the_formulas_the_properties_draw_are_taken() {
    let taken = accepted(2000);
    assert!(taken >= 300, "accepted {taken} of 2000");
}
