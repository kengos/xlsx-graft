//! `replaceable`: each thing that keeps a table from other rows; and `replaced`:
//! the order of the columns, the range, and the refusals in their order.

use super::super::WrittenCells;
use super::{replaceable, replaced};
use xlsx_graft_diagnostics::OpRefusal::{self, TableArray, TableHeader};
use xlsx_graft_package::PartName;
use xlsx_graft_write::ColumnSet;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::{ExistingTable, TableChange};

/// The table over `text` with the columns `names`.
fn table(text: &str, names: &[&str]) -> ExistingTable {
    ExistingTable {
        part: PartName::parse("/xl/tables/table1.xml").unwrap(),
        range: CellRange::parse(text).unwrap(),
        header_rows: 1,
        has_totals: false,
        of_cells: true,
        insert_row: false,
        extendable: true,
        columns: Some(names.iter().map(|&name| name.to_owned()).collect()),
    }
}

#[test]
fn only_the_one_table_of_a_sheet_with_one_header_row_can_take_other_rows() {
    let plain = table("A1:B2", &["a", "b"]);
    assert_eq!(replaceable(std::slice::from_ref(&plain)), Some(&plain));
    assert_eq!(replaceable(&[]), None);
    assert_eq!(replaceable(&[plain.clone(), plain.clone()]), None);
    for table in [
        ExistingTable {
            header_rows: 0,
            ..plain.clone()
        },
        ExistingTable {
            header_rows: 2,
            ..plain.clone()
        },
        ExistingTable {
            has_totals: true,
            ..plain.clone()
        },
        ExistingTable {
            of_cells: false,
            ..plain.clone()
        },
        ExistingTable {
            columns: None,
            ..plain
        },
    ] {
        assert_eq!(replaceable(&[table]), None);
    }
}

/// The new range and the order of the columns, or the reason and the range it is
/// about, of `table` for the texts `header` and the last row with a cell `last`
/// (`None` for no cell), with an array formula in the columns `arrays`.
fn outcome(
    table: &ExistingTable,
    header: &[Option<&str>],
    last: Option<u32>,
    arrays: &[u16],
) -> Result<(String, Vec<usize>), (OpRefusal, String)> {
    let header: Vec<Option<String>> = (header.iter())
        .map(|text| text.map(str::to_owned))
        .collect();
    let written = last.map(|last| {
        let mut set = ColumnSet::default();
        arrays.iter().for_each(|&column| set.insert(column, column));
        WrittenCells {
            rows: (1, last),
            columns: ColumnSet::default(),
            arrays: set,
        }
    });
    let found = replaced(table, &header, written.as_ref());
    let (range, edit) = found.map_err(|(reason, range)| (reason, range.to_string()))?;
    assert_eq!(edit.part, table.part);
    let TableChange::Replace {
        range: written,
        order,
    } = edit.change
    else {
        panic!("{:?}", edit.change);
    };
    assert_eq!(written, range);
    Ok((range.to_string(), order))
}

#[test]
fn the_columns_are_in_the_order_of_the_header_and_the_range_ends_at_the_last_row() {
    let table = table("B3:D9", &["a", "b", "c"]);
    let of = |header: [&str; 3], last| outcome(&table, &header.map(Some), last, &[1, 5]);
    let found = |range: &str, order: [usize; 3]| Ok((range.to_owned(), order.to_vec()));
    assert_eq!(of(["a", "b", "c"], Some(20)), found("B3:D20", [0, 1, 2]));
    assert_eq!(of(["c", "a", "b"], Some(5)), found("B3:D5", [2, 0, 1]));
    // No row below the header with a cell.
    for last in [Some(4), Some(3), Some(1), None] {
        assert_eq!(of(["b", "a", "c"], last), found("B3:D4", [1, 0, 2]));
    }
}

#[test]
fn a_header_that_is_not_each_name_once_is_refused_with_the_range_the_table_had() {
    let refused = |range: &str| Err((TableHeader, range.to_owned()));
    let three = table("B3:D9", &["a", "b", "c"]);
    let a = Some("a");
    for header in [
        &[][..],
        &[a, Some("b")],
        &[a, Some("b"), None],
        &[a, Some("b"), a],
        &[a, Some("b"), Some("C")],
        &[a, Some("b"), Some("c ")],
        &[a, Some("b"), Some("")],
        &[a, Some("b"), Some("c"), Some("d")],
    ] {
        // Before the array formula.
        assert_eq!(
            outcome(&three, header, Some(9), &[2]),
            refused("B3:D9"),
            "{header:?}"
        );
    }
    // A part whose own names are not unique.
    let twice = table("B3:C9", &["a", "a"]);
    assert_eq!(outcome(&twice, &[a, a], Some(9), &[]), refused("B3:C9"));
    // No row of a sheet is below the header.
    let last = table("A1048576:A1048576", &["a"]);
    assert_eq!(
        outcome(&last, &[a], Some(1_048_576), &[]),
        refused("A1048576:A1048576")
    );
}

#[test]
fn an_array_formula_in_a_column_of_the_table_is_refused_with_the_new_range() {
    let table = table("B3:C9", &["a", "b"]);
    let header = [Some("b"), Some("a")];
    for (column, refused) in [(1, false), (2, true), (3, true), (4, false)] {
        let expected = if refused {
            Err((TableArray, "B3:C5".to_owned()))
        } else {
            Ok(("B3:C5".to_owned(), vec![1, 0]))
        };
        assert_eq!(
            outcome(&table, &header, Some(5), &[column]),
            expected,
            "{column}"
        );
    }
}
