//! `grown_overlaps`: which tables share a cell with something else once they
//! end at a later row, as cases and as the ranges compared one by one.

use crate::sheet::{CellRange, grown_overlaps};
use proptest::prelude::*;
use xlsx_graft_cell::CellRef;

fn r(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

#[test]
fn a_table_that_would_grow_over_another_range_is_found() {
    let found = |tables: &[&str], others: &[&str]| {
        let list = |texts: &[&str]| texts.iter().map(|text| r(text)).collect::<Vec<_>>();
        grown_overlaps(&list(tables), 9, &list(others))
    };
    assert_eq!(found(&[], &["A1:B2"]), []);
    assert_eq!(found(&["A3:C5"], &[]), [false]);
    for (other, meets) in [
        ("C9:D20", true),
        ("C10:D20", false),
        ("D6:E6", false),
        ("A1:C2", false),
        ("C1:C3", true),
        ("A4:A4", true),
    ] {
        assert_eq!(found(&["A3:C5"], &[other]), [meets], "{other}");
        assert_eq!(found(&["A3:C5", other], &[])[0], meets, "{other}");
        assert_eq!(found(&[other, "A3:C5"], &[])[1], meets, "{other}");
    }
    // The one above meets the one below, which has nothing below it.
    assert_eq!(found(&["A1:B5", "A6:B6"], &[]), [true, false]);
    assert_eq!(
        found(&["A1:B5", "D1:E5", "E6:F6"], &["Z1:Z9"]),
        [false, true, false]
    );
    // The same range twice.
    assert_eq!(found(&["A1:B5", "A1:B5"], &[]), [true, true]);
}

fn ranges() -> impl Strategy<Value = Vec<CellRange>> {
    let cell = |columns, rows| {
        (columns, rows).prop_map(|(column, row)| CellRef::new(column, row).unwrap())
    };
    let range = (cell(1..12_u16, 1..12_u32), cell(1..12_u16, 1..12_u32));
    proptest::collection::vec(range.prop_map(|(a, b)| CellRange::new(a, b)), 0..6)
}

proptest! {
    #[test]
    fn it_says_what_comparing_each_pair_says(tables in ranges(), others in ranges()) {
        // No table starts below row 11.
        let last = 11;
        let grown = |range: CellRange| {
            CellRange::new(range.first(), CellRef::new(range.last().column(), last).unwrap())
        };
        let expected: Vec<bool> = (tables.iter().enumerate())
            .map(|(position, table)| {
                let beside = tables.iter().enumerate().filter(|(other, _)| *other != position);
                let mut all = beside.map(|(_, other)| other).chain(&others);
                all.any(|other| other.overlaps(grown(*table)))
            })
            .collect();
        prop_assert_eq!(grown_overlaps(&tables, last, &others), expected);
    }
}
