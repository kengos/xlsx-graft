//! `Layout`: what the layout ops of a sheet say, written into its worksheet
//! when the sheet is finished.

use super::{Layout, columns, overlap, overlap_stop};
use crate::write::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{
    CellRange, FrozenPanes, NewWorksheet, PasswordHash, SheetError, SheetProtection,
};

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

fn widths(layout: Layout) -> Vec<(u16, u16, f64)> {
    let mut sheet = NewWorksheet::new(false);
    layout.apply(&mut sheet, &[]).ok().unwrap();
    let columns = sheet.columns.unwrap();
    (columns.widths().iter())
        .map(|width| (width.first(), width.last(), width.width()))
        .collect()
}

#[test]
fn adjacent_columns_of_one_width_are_one_run_and_a_later_op_replaces_the_width_of_a_column() {
    let mut layout = Layout::default();
    layout.column_width(2, 4, 10.0);
    layout.column_width(3, 3, 20.0);
    layout.column_width(5, 6, 20.0);
    layout.column_width(8, 8, 20.0);
    layout.column_width(9, 9, 10.0);
    assert_eq!(
        widths(layout),
        [
            (2, 2, 10.0),
            (3, 3, 20.0),
            (4, 4, 10.0),
            (5, 6, 20.0),
            (8, 8, 20.0),
            (9, 9, 10.0)
        ]
    );
    let mut layout = Layout::default();
    layout.column_width(1, 3, 7.5);
    assert_eq!(widths(layout), [(1, 3, 7.5)]);
}

#[test]
fn a_width_shortens_the_runs_it_overlaps_and_removes_the_runs_it_covers() {
    let mut layout = Layout::default();
    layout.column_width(1, 10, 5.0);
    assert_eq!(layout.run_count(), 1);
    // In the middle of a run: the run is cut in two around the new one.
    layout.column_width(4, 6, 7.0);
    assert_eq!(layout.run_count(), 3);
    // Across the end of one run and the start of the next.
    layout.column_width(3, 8, 9.0);
    assert_eq!(layout.run_count(), 3);
    // Over the end of the last run, and before the first column.
    layout.column_width(10, 12, 1.0);
    // A run that covers several runs drops them.
    layout.column_width(2, 11, 2.0);
    assert_eq!(layout.run_count(), 3);
    assert_eq!(widths(layout), [(1, 1, 5.0), (2, 11, 2.0), (12, 12, 1.0)]);

    let mut layout = Layout::default();
    layout.column_width(5, 5, 1.0);
    layout.column_width(1, 16_384, 3.0);
    assert_eq!(layout.run_count(), 1);
    assert_eq!(widths(layout), [(1, 16_384, 3.0)]);

    // The columns at the ends of the range of columns.
    let mut layout = Layout::default();
    layout.column_width(1, 16_384, 3.0);
    layout.column_width(1, 1, 4.0);
    layout.column_width(16_384, 16_384, 4.0);
    assert_eq!(
        widths(layout),
        [(1, 1, 4.0), (2, 16_383, 3.0), (16_384, 16_384, 4.0)]
    );
}

#[test]
fn runs_of_one_width_that_follow_one_another_are_one_run_when_the_layout_is_written() {
    let mut layout = Layout::default();
    layout.column_width(1, 2, 5.0);
    layout.column_width(3, 4, 5.0);
    layout.column_width(5, 5, 6.0);
    layout.column_width(7, 8, 6.0);
    assert_eq!(layout.run_count(), 4);
    assert_eq!(widths(layout), [(1, 4, 5.0), (5, 5, 6.0), (7, 8, 6.0)]);
}

#[test]
fn a_width_that_replaces_all_the_columns_many_times_takes_one_run_each_time() {
    let mut layout = Layout::default();
    for width in 0..100_000_u32 {
        layout.column_width(1, 16_384, f64::from(width % 255));
        assert_eq!(layout.run_count(), 1);
    }
}

#[test]
fn a_layout_with_no_width_no_merge_and_nothing_else_writes_nothing() {
    let mut sheet = NewWorksheet::new(false);
    assert!(Layout::default().apply(&mut sheet, &[]).is_ok());
    assert!(sheet.columns.is_none() && sheet.merges.is_none());
    assert!(sheet.panes.is_none() && sheet.protection.is_none());
}

#[test]
fn the_panes_and_the_protection_of_the_last_op_are_written() {
    let mut layout = Layout::default();
    layout.freeze(FrozenPanes::new(1, 0).unwrap());
    layout.freeze(FrozenPanes::new(2, 3).unwrap());
    let hash = PasswordHash::sha512("p", [1; 16], 1).unwrap();
    layout.protect(SheetProtection::default());
    layout.protect(SheetProtection {
        password: Some(hash.clone()),
        ..SheetProtection::default()
    });
    let mut sheet = NewWorksheet::new(false);
    assert!(layout.apply(&mut sheet, &[]).is_ok());
    assert_eq!(sheet.panes, Some(FrozenPanes::new(2, 3).unwrap()));
    assert_eq!(sheet.protection.unwrap().password, Some(hash));
}

#[test]
fn merged_ranges_of_the_most_a_sheet_holds_ranges_are_written_and_counted() {
    let mut layout = Layout::default();
    for number in 1..=262_144_u32 {
        layout.merge(range(&format!("A{number}:B{number}")), 3);
    }
    assert_eq!(layout.merge_count(), 262_144);
    let mut sheet = NewWorksheet::new(false);
    assert!(layout.apply(&mut sheet, &[]).is_ok());
    assert_eq!(sheet.merges.unwrap().ranges().len(), 262_144);
}

#[test]
fn the_overlap_the_engine_finds_first_is_refused_at_the_line_of_the_later_range_of_its_pair() {
    let mut layout = Layout::default();
    for (text, line) in [("A1:B2", 3), ("D1:E1", 4), ("B2:C3", 5), ("A2:A3", 6)] {
        layout.merge(range(text), line);
    }
    let mut sheet = NewWorksheet::new(false);
    let Err(Stop::Refused(refused)) = layout.apply(&mut sheet, &[]) else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::MergeOverlap);
    // The engine finds the overlaps in the order of the ranges' places, so
    // the range of line 6 (A2:A3, overlapping A1:B2) comes before the range of
    // line 5 (B2:C3), though that op was given first.
    assert_eq!((refused.line, refused.op.as_str()), (6, "merge"));
    assert_eq!(
        (refused.pointer.as_str(), refused.hint.as_str()),
        ("/range", "A1:B2")
    );
}

#[test]
fn the_same_range_twice_overlaps_at_the_second() {
    let mut layout = Layout::default();
    for (text, line) in [("A1:B2", 3), ("A1:B2", 4), ("A1:B2", 5)] {
        layout.merge(range(text), line);
    }
    let mut sheet = NewWorksheet::new(false);
    let Err(Stop::Refused(refused)) = layout.apply(&mut sheet, &[]) else {
        panic!("not refused");
    };
    assert_eq!(refused.line, 4);
}

#[test]
fn an_error_of_merged_cells_other_than_an_overlap_is_the_engines_failure() {
    let error = SheetError::ColumnWidth { width: 300.0 };
    assert_eq!(overlap(&error), None);
    assert!(matches!(overlap_stop(&[], &error), Stop::Failed(_)));
    let overlapping = SheetError::MergeOverlap {
        range: range("B2:C3"),
        other: range("A1:B2"),
    };
    assert_eq!(
        overlap(&overlapping),
        Some((range("B2:C3"), range("A1:B2")))
    );
    // A range that the ops did not give is a mistake of the engine, not one
    // of the ops.
    assert!(matches!(overlap_stop(&[], &overlapping), Stop::Failed(_)));
    let given = [(range("A1:B2"), 3), (range("B2:C3"), 5)];
    let Stop::Refused(refused) = overlap_stop(&given, &overlapping) else {
        panic!("not refused");
    };
    assert_eq!(refused.line, 5);
}

#[test]
fn runs_of_columns_that_the_engine_refuses_are_an_engine_failure() {
    assert!(columns(Vec::new()).ok().unwrap().is_none());
    assert!(matches!(columns(vec![(5, 3, 1.0)]), Err(Stop::Failed(_))));
    assert!(matches!(
        columns(vec![(1, 2, 1.0), (2, 3, 1.0)]),
        Err(Stop::Failed(_))
    ));
    assert!(
        columns(vec![(1, 2, 1.0), (3, 3, 2.0)])
            .ok()
            .unwrap()
            .is_some()
    );
}
