//! `refusal_of`: the refusal of the ranges held, at the line of their op.

use super::refusal_of;
use crate::write::stop::{Extra, Stop};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, MergeAllError, SheetError};

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

fn refused(stop: Stop) -> (u64, String, OpRefusal, String, Extra) {
    let Stop::Refused(refused) = stop else {
        panic!("not refused: {stop:?}");
    };
    let refused = *refused;
    (
        refused.line,
        refused.pointer,
        refused.reason,
        refused.hint,
        refused.extra,
    )
}

#[test]
fn the_ranges_held_are_refused_at_the_line_of_their_op_with_the_hint_the_error_gives() {
    let held = [(range("A1:B2"), 4), (range("D1:E2"), 6)];
    let max = |limit: usize| Extra {
        max: Some(limit as u64),
        ..Extra::default()
    };
    let cases = [
        (
            MergeAllError {
                index: 1,
                error: SheetError::MergeOverlap {
                    range: range("D1:E2"),
                    other: range("A1:C3"),
                },
            },
            (6, OpRefusal::MergeOverlap, "A1:C3", Extra::default()),
        ),
        (
            MergeAllError {
                index: 0,
                error: SheetError::MergeTable {
                    range: range("A1:B2"),
                    table: range("J10:K12"),
                },
            },
            (4, OpRefusal::MergeTable, "J10:K12", Extra::default()),
        ),
        (
            MergeAllError {
                index: 1,
                error: SheetError::TooManyMerges {
                    count: 262_145,
                    limit: 262_144,
                },
            },
            (6, OpRefusal::MergesTooMany, "", max(262_144)),
        ),
    ];
    for (error, (line, reason, hint, extra)) in cases {
        let got = refused(refusal_of(&held, error));
        let expected = (line, "/range".to_owned(), reason, hint.to_owned(), extra);
        assert_eq!(got, expected);
    }
    // An error that has no range of the ops, or a position they do not have,
    // is the failure of the engine, and the line is 0.
    let single = SheetError::MergeSingleCell {
        range: range("C3:C3"),
    };
    let stop = refusal_of(
        &held,
        MergeAllError {
            index: 0,
            error: single,
        },
    );
    assert!(matches!(stop, Stop::Failed(_)));
    let past = SheetError::MergeOverlap {
        range: range("A1:B2"),
        other: range("A1:B2"),
    };
    let stop = refusal_of(
        &held,
        MergeAllError {
            index: 9,
            error: past,
        },
    );
    assert_eq!(refused(stop).0, 0);
}
