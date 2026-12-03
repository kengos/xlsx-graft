//! `ColumnsTree`: the greatest value written to a run of columns, against a
//! list of the values written, at the first and last column of a sheet and
//! in the runs between.

use crate::sheet::merges::ColumnsTree;
use proptest::prelude::*;

#[test]
fn a_tree_with_nothing_written_has_no_value_in_any_run() {
    let tree = ColumnsTree::new();
    assert_eq!(tree.max((1, 16_384)), None);
    assert_eq!(tree.max((5, 5)), None);
}

#[test]
fn the_value_of_a_run_is_in_the_columns_of_the_run_and_nowhere_else() {
    let mut tree = ColumnsTree::new();
    tree.raise((3, 6), (10, 0));
    assert_eq!(tree.max((3, 3)), Some((10, 0)));
    assert_eq!(tree.max((6, 6)), Some((10, 0)));
    assert_eq!(tree.max((1, 8)), Some((10, 0)));
    assert_eq!(tree.max((4, 5)), Some((10, 0)));
    assert_eq!(tree.max((1, 2)), None);
    assert_eq!(tree.max((7, 16_384)), None);
}

#[test]
fn the_greatest_value_is_kept_and_a_value_is_compared_by_its_row_then_its_position() {
    let mut tree = ColumnsTree::new();
    tree.raise((1, 4), (7, 2));
    tree.raise((3, 8), (5, 9));
    tree.raise((3, 3), (7, 5));
    assert_eq!(tree.max((1, 2)), Some((7, 2)));
    assert_eq!(tree.max((3, 3)), Some((7, 5)));
    assert_eq!(tree.max((4, 4)), Some((7, 2)));
    assert_eq!(tree.max((5, 8)), Some((5, 9)));
    assert_eq!(tree.max((9, 9)), None);
}

#[test]
fn the_first_and_last_columns_of_a_sheet_are_columns() {
    let mut tree = ColumnsTree::new();
    tree.raise((16_384, 16_384), (3, 1));
    assert_eq!(tree.max((16_384, 16_384)), Some((3, 1)));
    assert_eq!(tree.max((1, 16_383)), None);
    tree.raise((1, 1), (4, 2));
    assert_eq!(tree.max((1, 1)), Some((4, 2)));
    assert_eq!(tree.max((2, 16_383)), None);
    tree.raise((1, 16_384), (1, 3));
    assert_eq!(tree.max((2, 2)), Some((1, 3)));
    assert_eq!(tree.max((1, 16_384)), Some((4, 2)));
}

#[test]
fn a_column_past_the_sheet_is_kept_to_the_last_column() {
    let mut tree = ColumnsTree::new();
    tree.raise((16_384, 20_000), (2, 0));
    assert_eq!(tree.max((16_384, 16_384)), Some((2, 0)));
    assert_eq!(tree.max((0, 0)), None);
}

proptest! {
    #[test]
    fn the_greatest_value_of_a_run_agrees_with_a_list_of_the_values_written(
        writes in prop::collection::vec((1_u16..=40, 1_u16..=40, 1_u32..=9, 0_usize..9), 0..12),
        asks in prop::collection::vec((1_u16..=40, 1_u16..=40), 1..12),
    ) {
        let (mut tree, mut list) = (ColumnsTree::new(), Vec::new());
        for (a, b, row, position) in writes {
            let (first, last) = (a.min(b), a.max(b));
            tree.raise((first, last), (row, position));
            list.push((first, last, (row, position)));
        }
        for (a, b) in asks {
            let (first, last) = (a.min(b), a.max(b));
            let expected = list
                .iter()
                .filter(|(from, to, _)| *from <= last && first <= *to)
                .map(|(_, _, value)| *value)
                .max();
            prop_assert_eq!(tree.max((first, last)), expected);
        }
    }
}
