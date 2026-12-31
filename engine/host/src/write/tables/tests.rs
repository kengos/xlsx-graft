//! The ranges of the tables of a sheet and the refusals of the ones that
//! overlap, against a comparison of every pair of ranges.

use super::{HeldTables, PlacedTable, TableRange, Taken, apart, off_filters, off_merges};
use crate::write::content_op::AddTable;
use crate::write::stop::Stop;
use proptest::prelude::*;
use std::iter;
use xlsx_graft_cell::CellRef;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::NewTable;

/// A range in the first 12 columns and rows, of two rows or more.
fn range() -> impl Strategy<Value = CellRange> {
    (1..12_u16, 1..12_u32, 0..4_u16, 1..5_u32).prop_map(|(column, row, right, down)| {
        let last = CellRef::new(column + right, row + down).unwrap();
        CellRange::new(CellRef::new(column, row).unwrap(), last)
    })
}

/// The tables of `ranges`, the first on line 1.
fn tables(ranges: &[CellRange]) -> Vec<TableRange> {
    let table = |(line, range): (u64, &CellRange)| PlacedTable {
        line,
        table: NewTable {
            name: String::from("T"),
            range: *range,
            columns: Vec::new(),
            style: None,
            filter_buttons: true,
        },
    };
    let placed = (1..).zip(ranges).map(table);
    placed.map(|placed| TableRange::from(&placed)).collect()
}

fn overlap(a: CellRange, b: CellRange) -> bool {
    a.first().column() <= b.last().column()
        && b.first().column() <= a.last().column()
        && a.first().row() <= b.last().row()
        && b.first().row() <= a.last().row()
}

/// The line, the op and the hint of the refusal `found`; `None` for none.
fn place(found: Result<(), Stop>) -> Option<(u64, String, String)> {
    match found {
        Ok(()) => None,
        Err(Stop::Refused(refused)) => Some((refused.line, refused.op, refused.hint)),
        Err(other) => panic!("not refused: {other:?}"),
    }
}

/// The table on line `line`.
fn on(ranges: &[CellRange], line: u64) -> CellRange {
    ranges[usize::try_from(line).unwrap() - 1]
}

fn parsed(hint: &str) -> CellRange {
    CellRange::parse(hint).unwrap()
}

#[test]
fn the_other_ranges_of_a_sheet_are_not_read_when_no_table_is_added() {
    let taken = || iter::from_fn(|| -> Option<Taken> { panic!("a range was read") });
    assert_eq!(place(off_merges(taken(), &[])), None);
    assert_eq!(place(off_filters(taken(), &[])), None);
    let part = iter::from_fn(|| -> Option<CellRange> { panic!("a range was read") });
    assert_eq!(place(apart(part, &[])), None);
}

proptest! {
    #[test]
    fn tables_are_refused_exactly_when_two_of_them_share_a_cell(
        part in proptest::collection::vec(range(), 0..4),
        added in proptest::collection::vec(range(), 0..5),
    ) {
        let any = added.iter().enumerate().any(|(at, table)| {
            part.iter().chain(&added[..at]).any(|other| overlap(*table, *other))
        });
        let found = place(apart(part.iter().copied(), &tables(&added)));
        prop_assert_eq!(found.is_some(), any);
        if let Some((line, op, hint)) = found {
            prop_assert_eq!(op, "addTable");
            let (table, other) = (on(&added, line), parsed(&hint));
            prop_assert!(overlap(table, other));
            let before = &added[..usize::try_from(line).unwrap() - 1];
            prop_assert!(part.iter().chain(before).any(|range| *range == other));
        }
    }

    #[test]
    fn other_ranges_are_refused_exactly_when_one_shares_a_cell_with_a_table(
        others in proptest::collection::vec((range(), proptest::option::of(100..200_u64)), 0..4),
        added in proptest::collection::vec(range(), 0..4),
    ) {
        let placed = tables(&added);
        prop_assume!(apart(iter::empty(), &placed).is_ok());
        let taken = |&(range, line): &(CellRange, Option<u64>)| Taken { range, line };
        let taken: Vec<Taken> = others.iter().map(taken).collect();
        let any = added.iter().any(|a| others.iter().any(|(b, _)| overlap(*a, *b)));
        for (found, name) in [
            (off_merges(taken.iter().copied(), &placed), "merge"),
            (off_filters(taken.iter().copied(), &placed), "autoFilter"),
        ] {
            let found = place(found);
            prop_assert_eq!(found.is_some(), any);
            if let Some((line, op, hint)) = found {
                let hint = parsed(&hint);
                if op == "addTable" {
                    prop_assert!(overlap(on(&added, line), hint));
                    prop_assert!(others.contains(&(hint, None)));
                } else {
                    prop_assert_eq!(op, name);
                    prop_assert!(added.contains(&hint));
                    prop_assert!(
                        others.iter().any(|(range, at)| *at == Some(line) && overlap(*range, hint))
                    );
                }
            }
        }
    }

    #[test]
    fn a_table_ends_at_its_last_row_or_at_the_last_row_of_the_sheet_after_its_header(
        (column, row, count) in (1..16_000_u16, 1..1_048_576_u32, 1..300_usize),
        given in proptest::option::of(1..1_048_576_u32),
        sheet in 0..=1_048_576_u32,
    ) {
        let last_row = given.map(|more| row.saturating_add(more).min(1_048_576));
        let mut held = HeldTables::default();
        held.hold(AddTable {
            name: String::from("T"),
            at: CellRef::new(column, row).unwrap(),
            columns: vec![String::from("c"); count],
            last_row,
            style: None,
            filter_buttons: true,
        }, 7);
        prop_assert_eq!((held.count(), held.columns()), (1, count));
        let placed = held.placed(sheet);
        let last = CellRef::new(
            column + u16::try_from(count).unwrap() - 1,
            last_row.unwrap_or(if sheet > row { sheet } else { row + 1 }),
        );
        let expected = CellRange::new(CellRef::new(column, row).unwrap(), last.unwrap());
        prop_assert_eq!((placed[0].line, placed[0].table.range), (7, expected));
    }
}
