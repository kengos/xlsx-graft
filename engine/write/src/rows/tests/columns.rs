//! `ColumnSet`, and the columns a `SpooledRows` says its cells and its array
//! formulas are in.

use super::{finished, num, writer};
use crate::{ColumnSet, Row, RowCell, SpooledRows};
use std::num::NonZeroU32;
use xlsx_graft_cell::{CellRef, CellValue, FormulaKind};
use xlsx_graft_spool::MemorySpools;

/// The columns of `set`.
fn members(set: &ColumnSet) -> Vec<u16> {
    (1..=16_384)
        .filter(|&column| set.meets(column, column))
        .collect()
}

#[test]
fn a_set_holds_the_columns_added_across_its_words() {
    for (first, last) in [
        (1, 1),
        (1, 64),
        (64, 65),
        (3, 200),
        (128, 128),
        (16_384, 16_384),
        (1, 16_384),
    ] {
        let mut set = ColumnSet::default();
        assert_eq!(members(&set), []);
        set.insert(first, last);
        assert_eq!(members(&set), (first..=last).collect::<Vec<u16>>());
    }
    let mut set = ColumnSet::default();
    set.insert(70, 80);
    set.insert(2, 3);
    set.insert(300, 300);
    for (first, last, meets) in [
        (1, 1, false),
        (1, 2, true),
        (3, 9, true),
        (4, 69, false),
        (4, 70, true),
        (80, 90, true),
        (81, 299, false),
        (81, 16_384, true),
        (301, 16_384, false),
    ] {
        assert_eq!(set.meets(first, last), meets, "{first} to {last}");
    }
}

fn formula(column: u16, kind: FormulaKind) -> RowCell<'static> {
    let value = CellValue::Formula {
        text: "1",
        kind,
        result: None,
    };
    RowCell::new(column, None, value)
}

fn sets(rows: &SpooledRows) -> (Vec<u16>, Vec<u16>) {
    (members(rows.cell_columns()), members(rows.array_columns()))
}

#[test]
fn the_columns_are_those_of_every_cell_and_of_the_range_of_every_array_formula() {
    let last = |column, row| CellRef::new(column, row).unwrap();
    let metadata = NonZeroU32::MIN;
    let array = FormulaKind::Array { last: last(7, 9) };
    let spill = FormulaKind::DynamicArray {
        last: last(9, 3),
        metadata,
    };
    let rows = finished(&[
        (
            1,
            &[num(1, 1.0), RowCell::new(3, Some(1), CellValue::Empty)],
        ),
        (2, &[formula(5, array)]),
        (3, &[formula(2, FormulaKind::Normal), formula(9, spill)]),
        (4, &[]),
    ]);
    assert_eq!(sets(&rows), (vec![1, 2, 3, 5, 9], vec![5, 6, 7, 9]));
}

#[test]
fn a_cell_pushed_alone_is_in_the_columns_and_a_row_that_is_refused_is_not() {
    let mut spools = MemorySpools;
    let mut writer = writer(&mut spools);
    writer.open_row(1).unwrap();
    let _ = writer.push_cell(&num(4, 1.0)).unwrap();
    writer.push_cell(&num(4, 1.0)).unwrap_err();
    let last = CellRef::new(7, 1).unwrap();
    let _ = writer
        .push_cell(&formula(6, FormulaKind::Array { last }))
        .unwrap();
    writer.push(&Row::new(1, &[num(8, 1.0)])).unwrap_err();
    writer
        .push(&Row::new(2, &[num(9, 1.0), num(10, f64::NAN)]))
        .unwrap_err();
    assert_eq!(sets(&writer.finish().unwrap()), (vec![4, 6], vec![6, 7]));
}
