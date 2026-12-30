//! `Sqref`: how many ranges it takes and the text it is written as.

use super::range;
use crate::sheet::{CellRange, SheetError, Sqref};

#[test]
fn the_ranges_are_written_with_a_space_between_and_one_cell_as_the_cell() {
    let ranges = vec![
        range("B2:C3"),
        range("A1"),
        range("XFD1048576"),
        range("A1"),
    ];
    let sqref = Sqref::new(ranges.clone()).unwrap();
    assert_eq!(sqref.ranges(), ranges.as_slice());
    assert_eq!(sqref.to_string(), "B2:C3 A1 XFD1048576 A1");
}

#[test]
fn one_range_makes_a_sqref() {
    let sqref = Sqref::from(range("D4:E5"));
    assert_eq!(sqref.ranges(), [range("D4:E5")]);
    assert_eq!(sqref.to_string(), "D4:E5");
    assert_eq!(Sqref::from(range("D4")).to_string(), "D4");
}

#[test]
fn a_sqref_takes_1_to_8192_ranges() {
    assert_eq!(Sqref::new(Vec::new()), Err(SheetError::SqrefEmpty));
    let ranges: Vec<CellRange> = vec![range("A1"); 8_192];
    assert_eq!(Sqref::new(ranges).unwrap().ranges().len(), 8_192);
    let ranges = vec![range("A1"); 8_193];
    assert_eq!(
        Sqref::new(ranges),
        Err(SheetError::SqrefTooMany {
            count: 8_193,
            limit: 8_192
        })
    );
}

#[test]
fn each_refusal_of_a_sqref_says_why() {
    assert_eq!(SheetError::SqrefEmpty.to_string(), "no cell range is given");
    let error = SheetError::SqrefTooMany {
        count: 8_193,
        limit: 8_192,
    };
    assert_eq!(
        error.to_string(),
        "8193 cell ranges are more than the 8192 one element takes"
    );
}
