//! `HeldTables`: the header a cell or a merge touches, the ranges the tables
//! get, and what the session counts.

use super::HeldTables;
use crate::write::content_op::TableOp;
use xlsx_graft_cell::CellRef;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::NewTable;

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

/// The op of a table at `at` with `columns` columns and the `lastRow` given.
fn op(at: &str, columns: u16, last_row: Option<u32>) -> TableOp {
    TableOp {
        name: format!("At{at}"),
        at: CellRef::parse(at).unwrap(),
        columns: (0..columns).map(|n| format!("c{n}")).collect(),
        last_row,
        style: None,
        filter_buttons: false,
    }
}

/// Tables with the headers `B2:D2` and `F2:F2`, and `C5:D5`.
fn held() -> HeldTables {
    let mut held = HeldTables::default();
    held.hold(3, op("F2", 1, None));
    held.hold(4, op("B2", 3, Some(4)));
    held.hold(5, op("C5", 2, Some(9)));
    held
}

#[test]
fn a_cell_is_in_the_header_that_holds_it_and_in_none_beside_it() {
    let held = held();
    let found = |at: &str| {
        let header = held.header_at(CellRef::parse(at).unwrap());
        header.map(|header| header.to_string())
    };
    for (at, header) in [
        ("B2", "B2:D2"),
        ("D2", "B2:D2"),
        ("F2", "F2:F2"),
        ("C5", "C5:D5"),
        ("D5", "C5:D5"),
    ] {
        assert_eq!(found(at).as_deref(), Some(header), "{at}");
    }
    for at in ["A2", "E2", "G2", "C1", "C3", "B5", "E5", "XFD2"] {
        assert_eq!(found(at), None, "{at}");
    }
}

#[test]
fn a_merge_clears_the_header_cells_it_covers_but_its_top_left_one() {
    let held = held();
    let found = |merged: &str| {
        let header = held.header_cleared(range(merged));
        header.map(|header| header.to_string())
    };
    for (merged, header) in [
        ("D2:E2", None),
        ("D2:D9", Some("C5:D5")),
        ("D2:D4", None),
        ("C2:D2", Some("B2:D2")),
        ("A2:B2", Some("B2:D2")),
        ("A1:F6", Some("B2:D2")),
        ("D1:D2", Some("B2:D2")),
        ("E1:F2", Some("F2:F2")),
        ("F2:G2", None),
        ("A3:Z4", None),
        ("E2:E9", None),
    ] {
        assert_eq!(found(merged).as_deref(), header, "{merged}");
    }
}

#[test]
fn the_ranges_end_at_the_row_the_op_gave_or_the_last_of_the_sheet_but_below_the_header() {
    let ranges = |sheet_last: u32| -> Vec<(u64, String)> {
        let placed = held().placed(sheet_last).into_iter();
        placed
            .map(|placed| (placed.line, placed.table.range.to_string()))
            .collect()
    };
    let lines = |first: &str| {
        vec![
            (3, first.to_owned()),
            (4, "B2:D4".to_owned()),
            (5, "C5:D9".to_owned()),
        ]
    };
    assert_eq!(ranges(0), lines("F2:F3"));
    assert_eq!(ranges(3), lines("F2:F3"));
    assert_eq!(ranges(4), lines("F2:F4"));
    assert_eq!(ranges(1_048_576), lines("F2:F1048576"));
}

#[test]
fn a_table_is_placed_with_what_its_op_gave() {
    let mut held = HeldTables::default();
    held.hold(
        7,
        TableOp {
            style: Some("TableStyleDark1".to_owned()),
            filter_buttons: true,
            ..op("XFC1048575", 2, None)
        },
    );
    let placed = held.placed(9);
    assert_eq!(
        placed[0].table,
        NewTable {
            name: "AtXFC1048575".to_owned(),
            range: range("XFC1048575:XFD1048576"),
            columns: vec!["c0".to_owned(), "c1".to_owned()],
            style: Some("TableStyleDark1".to_owned()),
            filter_buttons: true,
        }
    );
    assert_eq!((placed.len(), placed[0].line), (1, 7));
}

#[test]
fn the_tables_and_their_columns_are_counted() {
    let none = HeldTables::default();
    assert_eq!((none.count(), none.column_count()), (0, 0));
    let held = held();
    assert_eq!((held.count(), held.column_count()), (3, 6));
}
