//! `follow`, on tables, rows and other ranges made at random, against the
//! conditions checked one table at a time and one pair of ranges at a time.

use super::{RowCells, follow};
use proptest::prelude::*;
use xlsx_graft_cell::{CellRef, CellValue, DateSystem, FormulaKind};
use xlsx_graft_package::PartName;
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_write::sheet::{CellRange, SheetTable};
use xlsx_graft_write::table::TableChange;
use xlsx_graft_write::{Row, RowCell, RowsWriter};

fn at(column: u16, row: u32) -> CellRef {
    CellRef::new(column, row).unwrap()
}

/// A range in the first 6 columns and 7 rows.
fn range() -> impl Strategy<Value = CellRange> {
    ((1..6_u16, 1..7_u32), (0..3_u16, 0..3_u32)).prop_map(|((column, row), (right, down))| {
        CellRange::new(at(column, row), at(column + right, row + down))
    })
}

/// A table on a range, with 0 to 2 header rows.
fn table() -> impl Strategy<Value = SheetTable> {
    let resizable = proptest::bool::weighted(0.9);
    (range(), 0..3_u32, resizable, any::<bool>()).prop_map(
        |(table, headers, resizable, insert_row)| {
            let (first, last) = (table.first(), table.last());
            let header = headers.checked_sub(1).map(|more| {
                let row = (first.row() + more).min(last.row());
                CellRange::new(first, at(last.column(), row))
            });
            SheetTable {
                part: PartName::parse("/xl/tables/table1.xml").unwrap(),
                table,
                header,
                insert_row,
                resizable,
            }
        },
    )
}

/// A cell of a row: its column, and the last column of its array formula.
type Cell = (u16, Option<u16>);

/// The rows of the numbers and cells `rows`, written by a `RowsWriter`.
fn written(rows: &[(u32, Vec<Cell>)]) -> Option<RowCells> {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, 1 << 20, DateSystem::Base1900);
    for (number, cells) in rows {
        let cell = |&(column, last): &Cell| {
            let formula = |last| CellValue::Formula {
                text: "A1",
                kind: FormulaKind::Array {
                    last: at(last, *number),
                },
                result: None,
            };
            RowCell::new(column, None, last.map_or(CellValue::Integer(1), formula))
        };
        let cells: Vec<RowCell<'_>> = cells.iter().map(cell).collect();
        writer.push(&Row::new(*number, &cells)).unwrap();
    }
    RowCells::of(&writer.finish().unwrap())
}

/// Rows from `first` on, each of one or two cells in the first 9 columns.
fn rows() -> impl Strategy<Value = Vec<(u32, Vec<Cell>)>> {
    let cell = (1..9_u16, proptest::option::weighted(0.15, 0..3_u16));
    let cells = proptest::collection::btree_map(1..9_u16, cell, 1..3);
    let steps = proptest::collection::vec((1..3_u32, cells), 1..4);
    (1..9_u32, steps).prop_map(|(first, steps)| {
        let mut number = first;
        let row = |(step, cells): (u32, std::collections::BTreeMap<u16, (u16, Option<u16>)>)| {
            let cells = cells.into_iter();
            let cells = cells.map(|(column, (_, more))| (column, more.map(|more| column + more)));
            let row = (number, cells.collect());
            number += step;
            row
        };
        steps.into_iter().map(row).collect()
    })
}

fn overlap(a: CellRange, b: CellRange) -> bool {
    a.first().column() <= b.last().column()
        && b.first().column() <= a.last().column()
        && a.first().row() <= b.last().row()
        && b.first().row() <= a.last().row()
}

/// The change of the table at `index`, from the conditions as they are written.
fn expected(
    (tables, index): (&[SheetTable], usize),
    rows: &[(u32, Vec<Cell>)],
    taken: &[CellRange],
) -> Option<TableChange> {
    let table = &tables[index];
    let (first, last) = (table.table.first(), table.table.last());
    let columns = first.column()..=last.column();
    let (first_row, last_row) = (rows[0].0, rows[rows.len() - 1].0);
    let cells: Vec<Cell> = rows.iter().flat_map(|(_, cells)| cells.clone()).collect();
    let has_cell = cells.iter().any(|(column, _)| columns.contains(column));
    let has_array = cells.iter().any(|&(column, last)| {
        last.is_some_and(|last| (column..=last).any(|column| columns.contains(&column)))
    });
    let start = table
        .header
        .map_or(first.row(), |header| header.last().row() + 1);
    let others = tables.iter().enumerate().filter(|(at, _)| *at != index);
    let mut others = others
        .map(|(_, other)| other.table)
        .chain(taken.iter().copied());
    let apart = tables.iter().enumerate().all(|(at, one)| {
        tables[..at]
            .iter()
            .all(|other| !overlap(one.table, other.table))
    });
    let grown = CellRange::new(first, at(last.column(), last_row.max(last.row())));
    let follows = table.resizable
        && (start..=last.row() + 1).contains(&first_row)
        && last_row > last.row()
        && has_cell
        && !has_array
        && apart
        && !others.any(|other| overlap(grown, other));
    let in_range = first_row <= last.row() && last_row >= first.row();
    if follows {
        Some(TableChange::Range(grown))
    } else {
        (table.insert_row && has_cell && in_range).then_some(TableChange::InsertRow)
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]
    #[test]
    fn a_table_changes_exactly_as_the_conditions_say(
        tables in proptest::collection::vec(table(), 0..4),
        rows in rows(),
        taken in proptest::collection::vec(range(), 0..2),
    ) {
        let mut tables = tables;
        for (number, table) in (1..).zip(&mut tables) {
            table.part = PartName::parse(&format!("/xl/tables/table{number}.xml")).unwrap();
        }
        let expected: Vec<(PartName, TableChange)> = (0..tables.len())
            .filter_map(|index| {
                let change = expected((&tables, index), &rows, &taken)?;
                Some((tables[index].part.clone(), change))
            })
            .collect();
        let cells = written(&rows).unwrap();
        prop_assert_eq!(follow(&tables, &cells, || taken.clone()), expected);
    }
}

#[test]
fn the_other_ranges_of_a_sheet_are_not_read_when_no_table_would_follow() {
    let cells = written(&[(9, vec![(1, None)])]).unwrap();
    assert_eq!(follow(&[], &cells, || panic!("the ranges were read")), []);
    let table = SheetTable {
        part: PartName::parse("/xl/tables/table1.xml").unwrap(),
        table: CellRange::parse("A1:B3").unwrap(),
        header: None,
        insert_row: true,
        resizable: true,
    };
    let tables = [table];
    assert_eq!(
        follow(&tables, &cells, || panic!("the ranges were read")),
        []
    );
    // The last row with a cell is the last row of the table, which has it
    // already.
    let cells = written(&[(3, vec![(1, None)])]).unwrap();
    assert_eq!(
        follow(&tables, &cells, || panic!("the ranges were read")),
        [(tables[0].part.clone(), TableChange::InsertRow)]
    );
    assert!(written(&[(1, Vec::new())]).is_none());
}
