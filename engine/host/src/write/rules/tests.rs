//! `HeldValidations` and `HeldFormats`: the rules a sheet holds, which the session counts, and the
//! values of the two rule ops that the tests of the sheets build.

use super::{HeldFormats, HeldValidations};
use crate::write::content_op::{FormatOp, ValidationOp};
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_write::sheet::CellRange;

pub(in crate::write) fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

/// A data validation of `A1:A5` that allows a formula, for the sheets' tests.
pub(in crate::write) fn validation() -> ValidationOp {
    use crate::write::content_op::{Alert, AlertStyle, ValidationKind};
    ValidationOp {
        range: range("A1:A5"),
        kind: ValidationKind::Custom("1".to_owned()),
        allow_blank: true,
        prompt: None,
        alert: Alert::Shown {
            style: AlertStyle::Stop,
            title: None,
            message: None,
        },
    }
}

/// A conditional format rule of `A1:A5` for duplicate values.
pub(in crate::write) fn format() -> FormatOp {
    use crate::write::content_op::FormatRule;
    FormatOp {
        range: range("A1:A5"),
        rule: FormatRule::DuplicateValues,
        style: Some("Red".to_owned()),
        stop_if_true: false,
    }
}

fn run() -> Run<'static> {
    Run {
        line: 4,
        op: "dataValidation",
        cuts: Vec::new(),
        formulas: false,
    }
}

#[test]
fn a_sheet_holds_and_counts_the_rules_it_is_given_and_the_session_counts_them_in_all() {
    let mut validations = HeldValidations::default();
    let mut formats = HeldFormats::default();
    let mut totals = Totals::default();
    assert_eq!((validations.count(), formats.count()), (0, 0));
    validations.add(&run(), validation(), &mut totals).unwrap();
    validations.add(&run(), validation(), &mut totals).unwrap();
    formats.add(&run(), format(), &mut totals).unwrap();
    assert_eq!((validations.count(), formats.count()), (2, 1));
    assert_eq!((totals.validations, totals.conditional_formats), (2, 1));
}

#[test]
fn a_rule_past_the_most_the_session_holds_is_refused_and_not_held() {
    let mut validations = HeldValidations::default();
    let mut formats = HeldFormats::default();
    let mut totals = Totals {
        validations: 65_536,
        conditional_formats: 65_536,
        ..Totals::default()
    };
    let Err(Stop::Refused(refused)) = validations.add(&run(), validation(), &mut totals) else {
        panic!("a data validation past the most was not refused");
    };
    assert_eq!(refused.reason.to_string(), "data_validations_too_many");
    let Err(Stop::Refused(refused)) = formats.add(&run(), format(), &mut totals) else {
        panic!("a conditional format past the most was not refused");
    };
    assert_eq!(refused.reason.to_string(), "conditional_formats_too_many");
    assert_eq!((validations.count(), formats.count()), (0, 0));
}

#[test]
fn the_remove_ops_change_nothing_while_a_sheet_writes_none_of_its_rules() {
    let mut validations = HeldValidations::default();
    let mut formats = HeldFormats::default();
    let mut totals = Totals::default();
    validations.add(&run(), validation(), &mut totals).unwrap();
    formats.add(&run(), format(), &mut totals).unwrap();
    validations.remove(range("A1:Z99"));
    formats.remove(range("A1:Z99"));
    assert_eq!((validations.count(), formats.count()), (1, 1));
}
