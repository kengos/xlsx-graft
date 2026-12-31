//! `followed`: the tables that follow the cells appended, one condition at a
//! time at both sides of its bound, and the `insertRow` of those that do not.

use super::super::WrittenCells;
use super::followed;
use xlsx_graft_package::PartName;
use xlsx_graft_write::ColumnSet;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::{ExistingTable, TableChange};

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

/// The table over `text` that takes every change.
fn table(text: &str) -> ExistingTable {
    ExistingTable {
        part: PartName::parse("/xl/tables/table1.xml").unwrap(),
        range: range(text),
        header_rows: 1,
        has_totals: false,
        of_cells: true,
        insert_row: false,
        extendable: true,
        reorderable: false,
    }
}

fn set(columns: &[u16]) -> ColumnSet {
    let mut set = ColumnSet::default();
    columns
        .iter()
        .for_each(|&column| set.insert(column, column));
    set
}

/// Cells in the rows `first` to `last` and the columns `columns`.
fn cells(first: u32, last: u32, columns: &[u16]) -> WrittenCells {
    WrittenCells {
        rows: (first, last),
        columns: set(columns),
        arrays: ColumnSet::default(),
    }
}

/// The change to each of `tables`, as text: its new range, `filled`, or none.
fn changes(tables: &[ExistingTable], written: &WrittenCells, others: &[&str]) -> Vec<String> {
    let tables: Vec<ExistingTable> = (tables.iter().zip(1..))
        .map(|(table, number)| ExistingTable {
            part: PartName::parse(&format!("/xl/tables/table{number}.xml")).unwrap(),
            ..table.clone()
        })
        .collect();
    let mut found = vec![String::new(); tables.len()];
    let others = || others.iter().map(|text| range(text)).collect();
    for edit in followed(&tables, written, others) {
        let position = tables.iter().position(|table| table.part == edit.part);
        found[position.unwrap()] = match edit.change {
            TableChange::Extend { range } => range.to_string(),
            TableChange::FillInsertRow => "filled".to_owned(),
            other @ TableChange::Replace { .. } => format!("{other:?}"),
        };
    }
    found
}

/// The change to `table` alone.
fn change(table: &ExistingTable, written: &WrittenCells, others: &[&str]) -> String {
    changes(std::slice::from_ref(table), written, others).remove(0)
}

#[test]
fn the_first_row_is_below_the_header_and_no_lower_than_the_row_under_the_table() {
    let of = |first, last| change(&table("B3:D5"), &cells(first, last, &[3]), &[]);
    for (first, last, expected) in [
        (3, 9, ""),
        (4, 9, "B3:D9"),
        (5, 6, "B3:D6"),
        (6, 6, "B3:D6"),
        (7, 9, ""),
        // The last row is in the table.
        (4, 5, ""),
        (6, 1_048_576, "B3:D1048576"),
    ] {
        assert_eq!(of(first, last), expected, "{first} to {last}");
    }
    let header_rows = |header_rows, first| {
        let table = ExistingTable {
            header_rows,
            ..table("B3:D5")
        };
        change(&table, &cells(first, 9, &[3]), &[])
    };
    assert_eq!(header_rows(0, 2), "");
    assert_eq!(header_rows(0, 3), "B3:D9");
    assert_eq!(header_rows(2, 4), "");
    assert_eq!(header_rows(2, 5), "B3:D9");
    assert_eq!(header_rows(u32::MAX, 6), "");
}

#[test]
fn a_table_with_a_totals_row_of_another_source_or_whose_part_is_not_whole_stays() {
    let written = cells(6, 7, &[3]);
    let plain = table("B3:D5");
    for table in [
        ExistingTable {
            has_totals: true,
            ..plain.clone()
        },
        ExistingTable {
            of_cells: false,
            ..plain.clone()
        },
        ExistingTable {
            extendable: false,
            ..plain.clone()
        },
    ] {
        assert_eq!(change(&table, &written, &[]), "", "{table:?}");
    }
    assert_eq!(change(&plain, &written, &[]), "B3:D7");
}

#[test]
fn a_cell_is_in_a_column_of_the_table_and_no_array_is() {
    for (columns, follows) in [
        (&[1, 5][..], false),
        (&[2], true),
        (&[4], true),
        (&[1, 3, 9], true),
    ] {
        let found = change(&table("B3:D5"), &cells(6, 7, columns), &[]);
        assert_eq!(found, if follows { "B3:D7" } else { "" }, "{columns:?}");
    }
    for (arrays, follows) in [(&[1, 5][..], true), (&[2], false), (&[4], false)] {
        let arrays = set(arrays);
        let written = WrittenCells {
            arrays,
            ..cells(6, 7, &[1, 2, 3, 4, 5])
        };
        let found = change(&table("B3:D5"), &written, &[]);
        assert_eq!(found, if follows { "B3:D7" } else { "" });
    }
}

#[test]
fn the_new_range_shares_no_cell_with_another_range() {
    let written = cells(6, 7, &[2, 6]);
    for (other, follows) in [
        ("D7:E9", false),
        ("D8:E9", true),
        ("E1:E9", true),
        ("B1:D2", true),
        ("D5:D5", false),
    ] {
        let expected = if follows { "B3:D7" } else { "" };
        assert_eq!(
            change(&table("B3:D5"), &written, &[other]),
            expected,
            "{other}"
        );
        let both = [table("B3:D5"), table(other)];
        assert_eq!(changes(&both, &written, &[])[0], expected, "{other}");
    }
    // Each table on its own: the first is stopped, the second is not.
    let both = [table("B3:D5"), table("F3:G5")];
    assert_eq!(changes(&both, &written, &["A7:B7"]), ["", "F3:G7"]);
}

#[test]
fn the_other_ranges_are_asked_for_only_when_a_table_would_follow() {
    let tables = [table("B3:D5")];
    let none = followed(&tables, &cells(8, 9, &[3]), || panic!("asked"));
    assert_eq!(none, []);
}

#[test]
fn a_table_that_does_not_follow_loses_its_insert_row_when_a_cell_is_in_it() {
    let empty = ExistingTable {
        insert_row: true,
        ..table("B3:D4")
    };
    for (first, last, columns, expected) in [
        (4, 4, &[2][..], "filled"),
        (4, 4, &[1, 5], ""),
        (4, 6, &[2], "B3:D6"),
        // The row the table shows is the last of its `ref`.
        (5, 5, &[2], "B3:D5"),
        (6, 7, &[2], ""),
        (1, 2, &[2], ""),
        (3, 3, &[2], "filled"),
    ] {
        let found = change(&empty, &cells(first, last, columns), &[]);
        assert_eq!(found, expected, "{first} to {last} {columns:?}");
    }
    // One that is stopped from following, by a merged range or its totals row.
    let written = cells(4, 6, &[2]);
    assert_eq!(change(&empty, &written, &["B6:C6"]), "filled");
    let totals = ExistingTable {
        has_totals: true,
        ..empty.clone()
    };
    assert_eq!(change(&totals, &written, &[]), "filled");
    let veiled = ExistingTable {
        extendable: false,
        ..empty
    };
    assert_eq!(change(&veiled, &written, &[]), "");
}
