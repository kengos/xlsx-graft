//! `ExistingSheet`: the refusal of the ops it does not take, the failure of
//! the engine for a value the ops were not checked for, and the refusal of
//! the ranges held at the save.

use super::{ExistingSheet, refusal, refusal_of};
use crate::support::package;
use crate::write::content_op::{CellOp, ContentOp};
use crate::write::op_run::Run;
use crate::write::stop::{Extra, Stop};
use crate::write::totals::Totals;
use serde_json::json;
use std::io::Cursor;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, MergeAllError, SheetEdit, SheetError};

const SHEET: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

fn sheet() -> ExistingSheet {
    let bytes = package(&[("xl/worksheets/sheet1.xml", SHEET)]);
    let mut diagnostics = Diagnostics::new();
    let opened = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics);
    let mut opened: Package<Cursor<Vec<u8>>> = opened.unwrap().unwrap();
    let part = PartName::parse("/xl/worksheets/sheet1.xml").unwrap();
    let limits = WriteLimits::default();
    let edit = SheetEdit::open(&mut opened, &part, &limits, &mut diagnostics);
    ExistingSheet::new(edit.unwrap().unwrap())
}

fn run() -> Run<'static> {
    Run {
        line: 9,
        op: "merge",
        cuts: Vec::new(),
    }
}

fn cell() -> ContentOp {
    ContentOp::Cell(CellOp {
        at: CellRef::parse("A1").unwrap(),
        replace_format: false,
        tagged: json!({"value": 1}),
    })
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
fn the_ops_that_write_cells_and_the_sheets_that_are_not_worksheets_are_refused_before_the_part_is_read()
 {
    let rows = ContentOp::Rows(Vec::new());
    let clear = ContentOp::Merge {
        range: range("A1:B2"),
        clear_values: true,
    };
    let keep = ContentOp::Merge {
        range: range("A1:B2"),
        clear_values: false,
    };
    assert_eq!(
        refusal(&rows, true),
        Some(("/sheet", OpRefusal::RowsOnExistingSheet))
    );
    assert_eq!(
        refusal(&rows, false),
        Some(("/sheet", OpRefusal::RowsOnExistingSheet))
    );
    assert_eq!(
        refusal(&cell(), false),
        Some(("/sheet", OpRefusal::NotWorksheet))
    );
    assert_eq!(
        refusal(&cell(), true),
        Some(("/sheet", OpRefusal::SheetNotAdded))
    );
    assert_eq!(
        refusal(&clear, true),
        Some(("/clearValues", OpRefusal::SheetNotAdded))
    );
    assert_eq!(
        refusal(&keep, false),
        Some(("/sheet", OpRefusal::NotWorksheet))
    );
    assert_eq!(refusal(&keep, true), None);
    assert_eq!(refusal(&ContentOp::Unprotect, true), None);
}

#[test]
fn apply_refuses_the_ops_that_refusal_names_in_case_it_is_given_one() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let stop = sheet.apply(&run(), cell(), &mut totals).unwrap_err();
    assert_eq!(
        refused(stop),
        (
            9,
            "/sheet".to_owned(),
            OpRefusal::SheetNotAdded,
            String::new(),
            Extra::default()
        )
    );
    let clear = ContentOp::Merge {
        range: range("A1:B2"),
        clear_values: true,
    };
    let stop = sheet.apply(&run(), clear, &mut totals).unwrap_err();
    assert_eq!(
        refused(stop),
        (
            9,
            "/clearValues".to_owned(),
            OpRefusal::SheetNotAdded,
            String::new(),
            Extra::default()
        )
    );
}

#[test]
fn a_value_the_engine_refuses_is_a_failure_of_the_engine() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let widths = sheet.apply(
        &run(),
        ContentOp::ColumnWidth {
            first: 5,
            last: 3,
            width: Some(1.0),
        },
        &mut totals,
    );
    assert!(matches!(widths, Err(Stop::Failed(_))));
    let heights = sheet.apply(
        &run(),
        ContentOp::RowHeight {
            row: 0,
            height: Some(1.0),
        },
        &mut totals,
    );
    assert!(matches!(heights, Err(Stop::Failed(_))));
    let panes = FrozenPanes::new(1, 1).unwrap();
    assert!(
        sheet
            .apply(&run(), ContentOp::Freeze(panes), &mut totals)
            .is_ok()
    );
    // Nothing was counted for the values that were refused.
    assert_eq!(
        (
            totals.column_runs,
            totals.row_heights,
            sheet.held().row_heights
        ),
        (0, 0, 0)
    );
}

#[test]
fn an_unmerge_lowers_the_count_of_the_ranges_held_by_the_sheet_and_by_the_session() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let merge = |text: &str| ContentOp::Merge {
        range: range(text),
        clear_values: false,
    };
    for text in ["A1:B2", "D1:E2", "A1:B2", "G1:H2", "J1:K2"] {
        sheet.apply(&run(), merge(text), &mut totals).unwrap();
    }
    assert_eq!((sheet.held().merges, totals.merges), (5, 5));
    // Both ranges with the corners `A1:B2` are removed by one `unmerge`.
    let unmerge = ContentOp::Unmerge(range("B2:A1"));
    sheet.apply(&run(), unmerge, &mut totals).unwrap();
    assert_eq!((sheet.held().merges, totals.merges), (3, 3));
    // A range removed and merged again is held once.
    sheet.apply(&run(), merge("A1:B2"), &mut totals).unwrap();
    assert_eq!((sheet.held().merges, totals.merges), (4, 4));
    totals.remove(sheet.held());
    assert_eq!(totals.merges, 0);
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

#[test]
fn finish_returns_the_edit_when_its_ranges_are_merged_and_an_error_for_the_ranges_refused() {
    let mut ok = sheet();
    let mut totals = Totals::default();
    let merge = ContentOp::Merge {
        range: range("A1:B2"),
        clear_values: false,
    };
    ok.apply(&run(), merge, &mut totals).unwrap();
    assert!(ok.finish().is_ok());
    let mut overlapping = sheet();
    for (line, text) in [(3, "A1:B2"), (5, "B2:C3")] {
        let run = Run {
            line,
            op: "merge",
            cuts: Vec::new(),
        };
        let merge = ContentOp::Merge {
            range: range(text),
            clear_values: false,
        };
        overlapping.apply(&run, merge, &mut totals).unwrap();
    }
    let stop = overlapping.finish().err().unwrap();
    let expected = (
        5,
        "/range".to_owned(),
        OpRefusal::MergeOverlap,
        "A1:B2".to_owned(),
        Extra::default(),
    );
    assert_eq!(refused(stop), expected);
}

#[test]
fn removing_what_an_existing_sheet_holds_subtracts_its_merges_runs_and_rows() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let ops = [
        ContentOp::Merge {
            range: range("A1:B2"),
            clear_values: false,
        },
        ContentOp::ColumnWidth {
            first: 1,
            last: 2,
            width: None,
        },
        ContentOp::ColumnWidth {
            first: 4,
            last: 4,
            width: Some(3.0),
        },
        ContentOp::RowHeight {
            row: 3,
            height: Some(2.0),
        },
        ContentOp::RowHeight {
            row: 3,
            height: None,
        },
    ];
    for op in ops {
        sheet.apply(&run(), op, &mut totals).unwrap();
    }
    let counted = |totals: &Totals| (totals.merges, totals.column_runs, totals.row_heights);
    assert_eq!(counted(&totals), (1, 2, 1));
    assert_eq!(
        (
            sheet.held().merges,
            sheet.held().column_runs,
            sheet.held().row_heights
        ),
        (1, 2, 1)
    );
    totals.remove(sheet.held());
    assert_eq!(counted(&totals), (0, 0, 0));
}
