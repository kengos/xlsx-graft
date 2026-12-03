//! `merge_all`: the same ranges as `merge` in order, each error with the
//! position of the range it refuses, the order of the errors when several
//! apply, ranges of the part that overlap each other, and an edit that is
//! as it was after an error.

use super::{NS, SHEET, TABLE, package, part, r, sheet, text, zip};
use crate::WriteLimits;
use crate::sheet::{CellRange, MergeAllError, SheetEdit, SheetError};
use xlsx_graft_diagnostics::Diagnostics;

const HELD: &str =
    r#"<mergeCells count="2"><mergeCell ref="A1:B2"/><mergeCell ref="D1:E2"/></mergeCells>"#;

fn ranges(list: &[&str]) -> Vec<CellRange> {
    list.iter().map(|text| r(text)).collect()
}

fn failed(index: usize, error: SheetError) -> Result<(), MergeAllError> {
    Err(MergeAllError { index, error })
}

/// The edit of a sheet that holds `A1:B2` and `D1:E2` and has a table at
/// `J10:K12`.
fn with_table(held: &str) -> SheetEdit {
    let table = format!(r#"<table xmlns="{NS}" ref="J10:K12"/>"#);
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{}/table" Target="../tables/table1.xml"/></Relationships>"#,
        super::R
    );
    let extra = [
        ("xl/worksheets/_rels/sheet1.xml.rels", "", rels.as_str()),
        ("xl/tables/table1.xml", TABLE, table.as_str()),
    ];
    let xml = sheet(&format!("<sheetData/>{held}"));
    let mut package = package(zip(&[&xml], &extra));
    let mut diagnostics = Diagnostics::new();
    let edit = SheetEdit::open(
        &mut package,
        &part(SHEET),
        &WriteLimits::default(),
        &mut diagnostics,
    );
    edit.unwrap().unwrap()
}

#[test]
fn no_range_changes_nothing() {
    let xml = sheet(&format!("<sheetData/>{HELD}"));
    let mut edit = super::open(&xml);
    assert_eq!(edit.merge_all(&[]), Ok(()));
    let output = super::run(&xml, |edit| edit.merge_all(&[]).unwrap());
    assert_eq!(output.sheet(), xml);
    assert!(output.holds(&xml));
}

#[test]
fn the_ranges_are_written_as_merge_writes_them_one_at_a_time() {
    let xml = sheet(&format!("<sheetData/>{HELD}<pageMargins/>"));
    let list = ["G1:H2", "C1:C2", "C3:D4", "B3:A5"];
    let all = text(&xml, |edit| edit.merge_all(&ranges(&list)).unwrap());
    let one_by_one = text(&xml, |edit| {
        for range in ranges(&list) {
            edit.merge(range).unwrap();
        }
    });
    assert_eq!(all, one_by_one);
    let expected = sheet(
        r#"<sheetData/><mergeCells count="6"><mergeCell ref="A1:B2"/><mergeCell ref="D1:E2"/><mergeCell ref="G1:H2"/><mergeCell ref="C1:C2"/><mergeCell ref="C3:D4"/><mergeCell ref="A3:B5"/></mergeCells><pageMargins/>"#,
    );
    assert_eq!(all, expected);
}

#[test]
fn each_range_that_merge_refuses_is_refused_at_its_position() {
    let mut edit = with_table(HELD);
    let single = edit.merge_all(&ranges(&["G1:H2", "C3"]));
    assert_eq!(
        single,
        failed(1, SheetError::MergeSingleCell { range: r("C3") })
    );
    let held = edit.merge_all(&ranges(&["G1:H2", "L1:L2", "B2:C3"]));
    let error = SheetError::MergeOverlap {
        range: r("B2:C3"),
        other: r("A1:B2"),
    };
    assert_eq!(held, failed(2, error));
    let among = edit.merge_all(&ranges(&["G1:H2", "H2:I3"]));
    let error = SheetError::MergeOverlap {
        range: r("H2:I3"),
        other: r("G1:H2"),
    };
    assert_eq!(among, failed(1, error));
    let table = edit.merge_all(&ranges(&["G1:H2", "K12:L13"]));
    let error = SheetError::MergeTable {
        range: r("K12:L13"),
        table: r("J10:K12"),
    };
    assert_eq!(table, failed(1, error));
    // Ranges that share an edge or a corner point only do not overlap.
    assert_eq!(edit.merge_all(&ranges(&["C1:C2", "C3:D4"])), Ok(()));
}

#[test]
fn when_several_errors_apply_the_first_kind_is_reported_in_the_order_of_the_doc() {
    let mut edit = with_table(HELD);
    // A single cell at 2, a table at 1, an overlap at 0.
    let list = ranges(&["B2:C3", "K12:L13", "G1"]);
    let error = SheetError::MergeSingleCell { range: r("G1") };
    assert_eq!(edit.merge_all(&list), failed(2, error));
    // A table at 1 and an overlap at 0.
    let error = SheetError::MergeTable {
        range: r("K12:L13"),
        table: r("J10:K12"),
    };
    assert_eq!(edit.merge_all(&list[..2]), failed(1, error));
}

#[test]
fn an_empty_list_merges_nothing_and_returns_ok_for_a_part_that_holds_more_than_the_most() {
    let held: String = (1..=262_145)
        .map(|row| format!(r#"<mergeCell ref="A{row}:B{row}"/>"#))
        .collect();
    let xml = sheet(&format!(
        r#"<sheetData/><mergeCells count="262145">{held}</mergeCells>"#
    ));
    let mut edit = super::open(&xml);
    assert_eq!(edit.merge_all(&[]), Ok(()));
    let output = super::run(&xml, |edit| edit.merge_all(&[]).unwrap());
    assert_eq!(output.sheet(), xml);
    assert!(output.holds(&xml));
}

#[test]
fn the_range_past_the_most_a_sheet_holds_is_refused_before_any_other_error() {
    let held: String = (1..=262_144)
        .map(|row| format!(r#"<mergeCell ref="A{row}:B{row}"/>"#))
        .collect();
    let xml = sheet(&format!(
        r#"<sheetData/><mergeCells count="262144">{held}</mergeCells>"#
    ));
    let mut edit = super::open(&xml);
    let error = SheetError::TooManyMerges {
        count: 262_145,
        limit: 262_144,
    };
    // The range at 1 is one cell, and the count is reported first.
    assert_eq!(
        edit.merge_all(&ranges(&["D1:E1", "G1"])),
        failed(0, error.clone())
    );
    edit.unmerge(r("A5:B5")).unwrap();
    assert_eq!(
        edit.merge_all(&ranges(&["D1:E1", "G1:H1"])),
        failed(1, error.clone())
    );
    assert_eq!(edit.merge_all(&ranges(&["D1:E1"])), Ok(()));
    assert_eq!(edit.merge_all(&ranges(&["G1:H1"])), failed(0, error));
}

#[test]
fn ranges_of_the_part_that_share_a_cell_are_not_looked_at_and_the_ranges_given_are_checked_one_at_a_time()
 {
    let overlapping =
        r#"<mergeCells count="2"><mergeCell ref="A1:B2"/><mergeCell ref="B2:C3"/></mergeCells>"#;
    let xml = sheet(&format!("<sheetData/>{overlapping}"));
    let list = ["G1:H2", "L1:L2"];
    let all = text(&xml, |edit| edit.merge_all(&ranges(&list)).unwrap());
    let one_by_one = text(&xml, |edit| {
        for range in ranges(&list) {
            edit.merge(range).unwrap();
        }
    });
    assert_eq!(all, one_by_one);
    let mut edit = super::open(&xml);
    // The `A1:B2` is taken before the `B1:B3`, and the `B2:C3` after it.
    let error = SheetError::MergeOverlap {
        range: r("B1:B3"),
        other: r("A1:B2"),
    };
    assert_eq!(
        edit.merge_all(&ranges(&["G1:H2", "B1:B3"])),
        failed(1, error)
    );
    // Two ranges given that overlap, while the part's ranges overlap too.
    let error = SheetError::MergeOverlap {
        range: r("H2:I3"),
        other: r("G1:H2"),
    };
    assert_eq!(
        edit.merge_all(&ranges(&["G1:H2", "H2:I3"])),
        failed(1, error)
    );
}

#[test]
fn ranges_given_that_overlap_nothing_are_merged_though_the_part_overlaps_itself() {
    let overlapping =
        r#"<mergeCells count="2"><mergeCell ref="A1:B2"/><mergeCell ref="B2:C3"/></mergeCells>"#;
    let xml = sheet(&format!("<sheetData/>{overlapping}"));
    // The ranges touch the part's at an edge or a corner only.
    let list = ["D1:D2", "A3:A4", "C4:D5", "A5:B6"];
    let mut edit = super::open(&xml);
    assert_eq!(edit.merge_all(&ranges(&list)), Ok(()));
}

#[test]
fn a_range_given_that_overlaps_only_one_of_the_ranges_of_the_part_that_overlap_is_refused() {
    let overlapping =
        r#"<mergeCells count="2"><mergeCell ref="A1:B2"/><mergeCell ref="B2:C3"/></mergeCells>"#;
    let xml = sheet(&format!("<sheetData/>{overlapping}"));
    let mut edit = super::open(&xml);
    for (given, other) in [("A1:A2", "A1:B2"), ("C3:D4", "B2:C3")] {
        let error = SheetError::MergeOverlap {
            range: r(given),
            other: r(other),
        };
        assert_eq!(
            edit.merge_all(&ranges(&["F1:G2", given])),
            failed(1, error),
            "{given}"
        );
    }
}

#[test]
fn of_the_ranges_of_the_part_a_range_given_overlaps_the_one_whose_bottom_row_is_the_greatest_is_other()
 {
    // `B1:C2` is first in the part, and `A1:B3` reaches row 3.
    let xml = sheet(
        r#"<sheetData/><mergeCells count="2"><mergeCell ref="B1:C2"/><mergeCell ref="A1:B3"/></mergeCells>"#,
    );
    let mut edit = super::open(&xml);
    let error = SheetError::MergeOverlap {
        range: r("B2:B3"),
        other: r("A1:B3"),
    };
    assert_eq!(edit.merge_all(&ranges(&["B2:B3"])), failed(0, error));
}

#[test]
fn the_overlap_reported_is_the_first_pair_from_the_top_row_down_not_the_first_merge_refuses() {
    let xml = sheet("<sheetData/>");
    let list = ranges(&["G10:H11", "H11:I12", "G1:H2", "H2:I3"]);
    let mut edit = super::open(&xml);
    let error = SheetError::MergeOverlap {
        range: r("H2:I3"),
        other: r("G1:H2"),
    };
    assert_eq!(edit.merge_all(&list), failed(3, error));
    // `merge` called for each refuses the range at position 1 first.
    let mut one_by_one = super::open(&xml);
    one_by_one.merge(list[0]).unwrap();
    let error = SheetError::MergeOverlap {
        range: r("H11:I12"),
        other: r("G10:H11"),
    };
    assert_eq!(one_by_one.merge(list[1]), Err(error));
    // The part's `A3:B4` is first in the part but is taken after the `A1:B2`
    // and the range given, so `other` is `A1:B2`.
    let xml = sheet(
        r#"<sheetData/><mergeCells count="2"><mergeCell ref="A3:B4"/><mergeCell ref="A1:B2"/></mergeCells>"#,
    );
    let mut edit = super::open(&xml);
    let error = SheetError::MergeOverlap {
        range: r("A2:A3"),
        other: r("A1:B2"),
    };
    assert_eq!(edit.merge_all(&ranges(&["A2:A3"])), failed(0, error));
}

#[test]
fn an_edit_that_returned_an_error_is_as_it_was() {
    let xml = sheet(&format!("<sheetData/>{HELD}"));
    let output = super::run(&xml, |edit| {
        assert!(edit.merge_all(&ranges(&["G1:H2", "B2:C3"])).is_err());
        assert!(edit.merge_all(&ranges(&["G1:H2", "C3"])).is_err());
        edit.merge_all(&ranges(&["G1:H2"])).unwrap();
        // G1:H2 was not kept by the calls that failed.
        edit.merge(r("H2:I3")).unwrap_err();
    });
    let expected = sheet(
        r#"<sheetData/><mergeCells count="3"><mergeCell ref="A1:B2"/><mergeCell ref="D1:E2"/><mergeCell ref="G1:H2"/></mergeCells>"#,
    );
    assert_eq!(output.sheet(), expected);
    let untouched = super::run(&xml, |edit| {
        assert!(edit.merge_all(&ranges(&["G1:H2", "B2:C3"])).is_err());
    });
    assert!(untouched.holds(&xml));
}

#[test]
fn the_error_says_the_position_and_the_cause() {
    let error = MergeAllError {
        index: 3,
        error: SheetError::MergeSingleCell { range: r("C3") },
    };
    assert_eq!(
        error.to_string(),
        "the range at position 3 of the list cannot be merged: the range C3:C3 is one cell, which cannot be merged"
    );
}
