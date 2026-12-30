//! `HeldFormats`: the rules a sheet holds, which the session counts.

use super::HeldFormats;
use crate::write::content_op::FormatOp;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_write::sheet::CellRange;

pub(in crate::write) fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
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
        op: "conditionalFormat",
        cuts: Vec::new(),
        formulas: false,
        changes: 0,
    }
}

#[test]
fn a_sheet_holds_and_counts_the_rules_it_is_given_and_the_session_counts_them_in_all() {
    let mut formats = HeldFormats::default();
    let mut totals = Totals::default();
    assert_eq!(formats.count(), 0);
    formats.add(&run(), format(), &mut totals).unwrap();
    formats.add(&run(), format(), &mut totals).unwrap();
    assert_eq!((formats.count(), totals.conditional_formats), (2, 2));
}

#[test]
fn a_rule_past_the_most_the_session_holds_is_refused_and_not_held() {
    let mut formats = HeldFormats::default();
    let mut totals = Totals {
        conditional_formats: 65_536,
        ..Totals::default()
    };
    let Err(Stop::Refused(refused)) = formats.add(&run(), format(), &mut totals) else {
        panic!("a conditional format past the most was not refused");
    };
    assert_eq!(refused.reason.to_string(), "conditional_formats_too_many");
    assert_eq!(formats.count(), 0);
}

#[test]
fn the_remove_op_changes_nothing_while_a_sheet_writes_none_of_its_rules() {
    let mut formats = HeldFormats::default();
    let mut totals = Totals::default();
    formats.add(&run(), format(), &mut totals).unwrap();
    formats.remove(range("A1:Z99"));
    assert_eq!(formats.count(), 1);
}
