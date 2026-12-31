//! `replaceable`: each thing that keeps a table from other rows; and `replaced`:
//! the range, and the refusals in their order.

use super::super::WrittenCells;
use super::{replaceable, replaced};
use xlsx_graft_diagnostics::OpRefusal::{self, TableArray, TableHeader};
use xlsx_graft_package::PartName;
use xlsx_graft_write::ColumnSet;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::{ExistingTable, HeaderOrder, TableChange};

/// The table over `text`, which can take other rows.
fn table(text: &str) -> ExistingTable {
    ExistingTable {
        part: PartName::parse("/xl/tables/table1.xml").unwrap(),
        range: CellRange::parse(text).unwrap(),
        header_rows: 1,
        has_totals: false,
        of_cells: true,
        insert_row: false,
        extendable: true,
        reorderable: true,
    }
}

#[test]
fn only_the_one_table_of_a_sheet_with_one_header_row_can_take_other_rows() {
    let plain = table("A1:B2");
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
            reorderable: false,
            ..plain
        },
    ] {
        assert_eq!(replaceable(&[table]), None);
    }
}

/// The new range and the order of the columns, or the reason and the range it is
/// about, of `table` for the order `order` (`None` for a header that is not the
/// names) and the last row with a cell `last`
/// (`None` for no cell), with an array formula in the columns `arrays`.
fn outcome(
    table: &ExistingTable,
    order: Option<&[usize]>,
    last: Option<u32>,
    arrays: &[u16],
) -> Result<(String, Vec<usize>), (OpRefusal, String)> {
    let written = last.map(|last| {
        let mut set = ColumnSet::default();
        arrays.iter().for_each(|&column| set.insert(column, column));
        WrittenCells {
            rows: (1, last),
            columns: ColumnSet::default(),
            arrays: set,
        }
    });
    let order = order.map_or(HeaderOrder::NotTheNames, |order| {
        HeaderOrder::Order(order.to_vec())
    });
    let found = replaced(table, order, written.as_ref());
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
fn the_columns_are_in_the_order_given_and_the_range_ends_at_the_last_row() {
    let table = table("B3:D9");
    let of = |order: [usize; 3], last| outcome(&table, Some(&order), last, &[1, 5]);
    let found = |range: &str, order: [usize; 3]| Ok((range.to_owned(), order.to_vec()));
    assert_eq!(of([0, 1, 2], Some(20)), found("B3:D20", [0, 1, 2]));
    assert_eq!(of([2, 0, 1], Some(5)), found("B3:D5", [2, 0, 1]));
    // No row below the header with a cell.
    for last in [Some(4), Some(3), Some(1), None] {
        assert_eq!(of([1, 0, 2], last), found("B3:D4", [1, 0, 2]));
    }
}

#[test]
fn a_header_that_gives_no_order_is_refused_with_the_range_the_table_had() {
    let refused = |range: &str| Err((TableHeader, range.to_owned()));
    // Before the array formula.
    let three = table("B3:D9");
    assert_eq!(outcome(&three, None, Some(20), &[2]), refused("B3:D9"));
    // No row of a sheet is below the header; one is below the row before it.
    let before = table("A1048575:A1048576");
    for last in [Some(1_048_575), Some(1_048_576)] {
        let got = outcome(&before, Some(&[0]), last, &[]);
        assert_eq!(got, Ok(("A1048575:A1048576".to_owned(), vec![0])));
    }
    let last = table("A1048576:A1048576");
    assert_eq!(
        outcome(&last, Some(&[0]), Some(1_048_576), &[]),
        refused("A1048576:A1048576")
    );
}

#[test]
fn an_array_formula_in_a_column_of_the_table_is_refused_with_the_new_range() {
    let table = table("B3:C9");
    for (column, refused) in [(1, false), (2, true), (3, true), (4, false)] {
        let expected = if refused {
            Err((TableArray, "B3:C5".to_owned()))
        } else {
            Ok(("B3:C5".to_owned(), vec![1, 0]))
        };
        assert_eq!(
            outcome(&table, Some(&[1, 0]), Some(5), &[column]),
            expected,
            "{column}"
        );
    }
}
