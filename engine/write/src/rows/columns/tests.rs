//! `ColumnSet`: the columns added are found, at the ends of its words and of
//! the sheet, against a set of numbers; and the sets of the rows written, by
//! `push` and by `push_cell`, a call that is refused aside.

use super::ColumnSet;
use crate::{Row, RowCell, RowsWriter, SpooledRows};
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::num::NonZeroU32;
use xlsx_graft_cell::{CellRef, CellValue, DateSystem, FormulaKind};
use xlsx_graft_spool::MemorySpools;

/// A column, more often one at an end of a word or of the sheet.
fn column() -> impl Strategy<Value = u16> {
    prop_oneof![
        proptest::sample::select(
            &[
                1_u16, 2, 63, 64, 65, 128, 129, 16_320, 16_321, 16_383, 16_384
            ][..]
        ),
        1..=16_384_u16,
    ]
}

proptest! {
    #[test]
    fn a_run_of_columns_holds_one_of_the_set_exactly_when_one_was_added(
        added in proptest::collection::vec((column(), column()), 0..4),
        (first, last) in (column(), column()),
    ) {
        let mut set = ColumnSet::new();
        let mut expected = BTreeSet::new();
        for (first, last) in added {
            set.add(first, last);
            expected.extend(first..=last);
        }
        let any = (first..=last).any(|column| expected.contains(&column));
        prop_assert_eq!(set.any_in(first, last), any);
        prop_assert_eq!(format!("{set:?}"), format!("{expected:?}"));
    }
}

#[test]
fn columns_outside_the_sheet_are_in_no_set() {
    let mut set = ColumnSet::new();
    set.add(16_380, u16::MAX);
    assert_eq!(format!("{set:?}"), "{16380, 16381, 16382, 16383, 16384}");
    assert!(!set.any_in(16_385, u16::MAX));
}

fn array(column: u16, last: &str, metadata: Option<u32>) -> RowCell<'static> {
    let last = CellRef::parse(last).unwrap();
    let kind = match metadata.and_then(NonZeroU32::new) {
        Some(metadata) => FormulaKind::DynamicArray { last, metadata },
        None => FormulaKind::Array { last },
    };
    let value = CellValue::Formula {
        text: "A1",
        kind,
        result: None,
    };
    RowCell::new(column, None, value)
}

/// The columns of the cells and of the array formulas of `rows`.
fn sets(rows: &SpooledRows) -> (String, String) {
    let sets = (rows.cell_columns(), rows.array_columns());
    (format!("{:?}", sets.0), format!("{:?}", sets.1))
}

#[test]
fn the_columns_of_the_rows_written_are_those_of_the_cells_and_of_the_array_formulas() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, 1 << 20, DateSystem::Base1900);
    let normal = CellValue::Formula {
        text: "A1",
        kind: FormulaKind::Normal,
        result: None,
    };
    let cells = [
        RowCell::new(1, Some(1), CellValue::Empty),
        RowCell::new(3, None, normal),
        array(5, "G2", None),
    ];
    writer.push(&Row::new(2, &cells)).unwrap();
    // A row that is refused at its second cell adds nothing.
    let refused = [
        array(10, "K3", None),
        RowCell::new(11, None, CellValue::Number(f64::NAN)),
    ];
    assert!(writer.push(&Row::new(3, &refused)).is_err());
    writer.open_row(4).unwrap();
    let written = writer.push_cell(&array(20, "U4", Some(1)));
    assert!(written.is_ok());
    assert!(writer.push_cell(&array(30, "A1", None)).is_err());
    let rows = writer.finish().unwrap();
    let expected = ("{1, 3, 5, 20}".to_owned(), "{5, 6, 7, 20, 21}".to_owned());
    assert_eq!(sets(&rows), expected);
}
