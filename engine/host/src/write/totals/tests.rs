//! `Totals`: the counts of what the sheets of a session hold, and the limits
//! each is held against.

use super::{Held, Totals};
use crate::write::op_run::Run;
use crate::write::stop::Stop;

fn run(op: &'static str) -> Run<'static> {
    Run {
        line: 7,
        op,
        cuts: Vec::new(),
        formulas: false,
        changes: 0,
    }
}

/// The refusal of `result`: its reason, the pointer, the hint and the `max`.
fn refusal(op: &str, result: Result<(), Stop>) -> (String, String, String, Option<u64>) {
    let Err(Stop::Refused(refused)) = result else {
        panic!("not refused");
    };
    assert_eq!((refused.line, refused.op.as_str()), (7, op));
    crate::write::tests::page_rows::assert_refusal_allowed(
        op,
        &refused.reason.to_string(),
        &refused.hint,
        &refused.pointer,
    );
    (
        refused.reason.to_string(),
        refused.pointer,
        refused.hint,
        refused.extra.max,
    )
}

fn held(validations: usize, conditional_formats: usize) -> Held {
    Held {
        merges: 0,
        column_runs: 0,
        sheets_with_rows: 0,
        row_heights: 0,
        validations,
        conditional_formats,
    }
}

#[test]
fn the_65534th_data_validation_is_counted_and_the_65535th_is_refused_without_being_counted() {
    let mut totals = Totals {
        validations: 65_533,
        ..Totals::default()
    };
    totals.add_validation(&run("dataValidation")).unwrap();
    assert_eq!(totals.validations, 65_534);
    assert_eq!(
        refusal(
            "dataValidation",
            totals.add_validation(&run("dataValidation"))
        ),
        (
            "data_validations_too_many".to_owned(),
            String::new(),
            String::new(),
            Some(65_534)
        )
    );
    assert_eq!(totals.validations, 65_534);
}

#[test]
fn the_65536th_conditional_format_is_counted_and_the_65537th_is_refused_without_being_counted() {
    let mut totals = Totals {
        conditional_formats: 65_535,
        ..Totals::default()
    };
    totals.add_format(&run("conditionalFormat")).unwrap();
    assert_eq!(totals.conditional_formats, 65_536);
    assert_eq!(
        refusal(
            "conditionalFormat",
            totals.add_format(&run("conditionalFormat"))
        ),
        (
            "conditional_formats_too_many".to_owned(),
            String::new(),
            String::new(),
            Some(65_536)
        )
    );
    assert_eq!(totals.conditional_formats, 65_536);
}

#[test]
fn the_rules_of_a_deleted_sheet_are_subtracted_from_the_counts() {
    let mut totals = Totals {
        validations: 65_536,
        conditional_formats: 65_536,
        merges: 3,
        ..Totals::default()
    };
    totals.remove(Held {
        merges: 1,
        ..held(40_000, 10)
    });
    assert_eq!(
        (
            totals.validations,
            totals.conditional_formats,
            totals.merges
        ),
        (25_536, 65_526, 2)
    );
    totals.add_validation(&run("dataValidation")).unwrap();
    totals.add_format(&run("conditionalFormat")).unwrap();
    assert_eq!(
        (totals.validations, totals.conditional_formats),
        (25_537, 65_527)
    );
}
