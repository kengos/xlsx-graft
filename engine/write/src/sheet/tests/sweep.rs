//! `first_overlap`: the ranges that overlap found with trees of the columns
//! taken by top row, and its agreement with comparing every pair that
//! involves a range given; and `overlapping`, the ranges given that overlap a
//! held one, the same way.

use super::range;
use crate::sheet::CellRange;
use crate::sheet::merges::{first_overlap, overlap_indices, overlapping};
use proptest::prelude::*;
use xlsx_graft_cell::CellRef;

#[test]
fn ranges_that_only_touch_have_no_overlap() {
    let added = [range("A1:B2"), range("C1:D2"), range("A3:B4"), range("E5")];
    assert_eq!(first_overlap(&[], &added), None);
    assert_eq!(first_overlap(&[], &[]), None);
    assert_eq!(first_overlap(&[range("A1:B2")], &[range("C3:D4")]), None);
}

#[test]
fn an_added_range_that_overlaps_an_existing_one_is_the_later_of_the_pair() {
    let existing = [range("A1:C3"), range("E1:F2")];
    let got = first_overlap(&existing, &[range("H1:H2"), range("B3:B6")]);
    assert_eq!(got, Some((range("B3:B6"), range("A1:C3"))));
    let got = first_overlap(&existing, &[range("F2:G3")]);
    assert_eq!(got, Some((range("F2:G3"), range("E1:F2"))));
}

#[test]
fn the_overlap_is_given_as_positions_in_the_existing_ranges_followed_by_the_added_ones() {
    let existing = [range("A1:C3"), range("E1:F2")];
    let added = [range("H1:H2"), range("B3:B6")];
    assert_eq!(overlap_indices(&existing, &added), Some((3, 0)));
    assert_eq!(overlap_indices(&existing, &[range("F2:G3")]), Some((2, 1)));
    let twice = [range("J1:K2"), range("J1:K2")];
    assert_eq!(overlap_indices(&existing, &twice), Some((3, 2)));
    assert_eq!(overlap_indices(&existing, &[range("H1:H2")]), None);
}

#[test]
fn ranges_with_the_same_top_row_are_taken_from_the_left_column_first() {
    let given = [range("C1:E1"), range("A1:C1"), range("B1:C1")];
    assert_eq!(overlap_indices(&[], &given), Some((2, 1)));
}

#[test]
fn the_same_range_twice_and_a_range_inside_another_overlap() {
    let got = first_overlap(&[], &[range("A1:B2"), range("A1:B2")]);
    assert_eq!(got, Some((range("A1:B2"), range("A1:B2"))));
    let got = first_overlap(&[], &[range("C3:D4"), range("A1:H9")]);
    assert_eq!(got, Some((range("A1:H9"), range("C3:D4"))));
}

#[test]
fn an_overlap_with_the_range_whose_left_column_is_right_of_the_new_ranges_left_column_is_found() {
    let got = first_overlap(&[], &[range("B1:C3"), range("A2:B2")]);
    assert_eq!(got, Some((range("A2:B2"), range("B1:C3"))));
}

#[test]
fn a_range_whose_bottom_row_is_above_a_later_range_does_not_overlap_it() {
    let added = [
        range("A1:B2"),
        range("A3:B4"),
        range("A5:B6"),
        range("B7:C8"),
        range("A9:A9"),
    ];
    assert_eq!(first_overlap(&[], &added), None);
}

#[test]
fn ranges_of_the_held_list_that_overlap_each_other_are_not_compared() {
    let held = [range("A1:B2"), range("B2:C3"), range("B1:B4")];
    let given = [range("E1:F2"), range("A5:A6")];
    assert_eq!(first_overlap(&held, &given), None);
    assert_eq!(overlap_indices(&held, &[]), None);
}

#[test]
fn a_given_range_that_overlaps_one_of_held_ranges_that_overlap_each_other_is_found() {
    // The given range overlaps both; `other` is the one whose bottom
    // row is the greatest, which is later in the list.
    let held = [range("B1:C2"), range("A1:B3")];
    let got = first_overlap(&held, &[range("B2:B3")]);
    assert_eq!(got, Some((range("B2:B3"), range("A1:B3"))));
    assert_eq!(overlap_indices(&held, &[range("B2:B3")]), Some((2, 1)));
    let got = first_overlap(&held, &[range("C1:C2")]);
    assert_eq!(got, Some((range("C1:C2"), range("B1:C2"))));
    // `A1:B2` is taken before the range given, and `B2:C3` after it.
    let held = [range("A1:B2"), range("B2:C3")];
    let got = first_overlap(&held, &[range("B1:B3")]);
    assert_eq!(got, Some((range("B1:B3"), range("A1:B2"))));
}

#[test]
fn a_held_range_taken_after_a_given_range_it_overlaps_reports_the_given_one_as_later() {
    let held = [range("A3:B4")];
    let given = [range("A2:A3")];
    assert_eq!(overlap_indices(&held, &given), Some((1, 0)));
    assert_eq!(first_overlap(&held, &given), Some((given[0], held[0])));
}

#[test]
fn the_pair_is_the_first_found_from_the_top_row_down() {
    let given = [
        range("G10:H11"),
        range("H11:I12"),
        range("G1:H2"),
        range("H2:I3"),
    ];
    assert_eq!(overlap_indices(&[], &given), Some((3, 2)));
}

fn any_range() -> impl Strategy<Value = CellRange> {
    ((1_u16..=7, 1_u32..=7), (1_u16..=7, 1_u32..=7)).prop_map(|((c1, r1), (c2, r2))| {
        CellRange::new(CellRef::new(c1, r1).unwrap(), CellRef::new(c2, r2).unwrap())
    })
}

#[test]
fn each_range_given_is_told_apart_from_the_others_and_not_compared_with_them() {
    let held = [range("C3:D4"), range("A9:B9")];
    let given = [
        range("A1:C3"),
        range("A1:C2"),
        range("A1:B8"),
        range("D4:E9"),
        range("B9:C9"),
        range("E3:E4"),
        range("A10:D10"),
    ];
    let expected = [true, false, false, true, true, false, false];
    assert_eq!(overlapping(&held, &given), expected);
    assert_eq!(overlapping(&[], &given), [false; 7]);
    assert_eq!(overlapping(&held, &[]), Vec::<bool>::new());
}

proptest! {
    #[test]
    fn the_ranges_that_overlap_a_held_one_agree_with_comparing_every_pair(
        held in prop::collection::vec(any_range(), 0..8),
        given in prop::collection::vec(any_range(), 0..8),
    ) {
        let brute: Vec<bool> = (given.iter())
            .map(|range| held.iter().any(|other| other.overlaps(*range)))
            .collect();
        prop_assert_eq!(overlapping(&held, &given), brute);
    }

    #[test]
    fn the_search_agrees_with_comparing_every_pair_that_has_a_given_range(
        held in prop::collection::vec(any_range(), 0..6),
        given in prop::collection::vec(any_range(), 0..10),
    ) {
        let all: Vec<_> = held.iter().chain(&given).copied().collect();
        let brute = (held.len()..all.len()).any(|j| (0..j).any(|i| all[i].overlaps(all[j])));
        match overlap_indices(&held, &given) {
            None => prop_assert!(!brute),
            Some((later, earlier)) => {
                prop_assert!(brute);
                prop_assert!(later >= held.len());
                prop_assert!(earlier < later);
                prop_assert!(all[later].overlaps(all[earlier]));
            }
        }
    }
}
