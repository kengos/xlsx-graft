//! `ColumnRuns`: a value set on columns replaces the values of the columns it
//! overlaps and keeps the parts of the runs outside them.

use super::ColumnRuns;

fn runs<W: Copy>(set: &ColumnRuns<W>) -> Vec<(u16, u16, W)> {
    set.iter().collect()
}

#[test]
fn a_value_in_the_middle_of_a_run_cuts_it_in_two() {
    let mut set = ColumnRuns::default();
    assert_eq!(set.len(), 0);
    set.set(1, 10, 5_u8);
    set.set(4, 6, 7);
    assert_eq!(set.len(), 3);
    assert_eq!(runs(&set), [(1, 3, 5), (4, 6, 7), (7, 10, 5)]);
}

#[test]
fn a_value_over_the_ends_of_runs_shortens_them_and_removes_the_runs_it_covers() {
    let mut set = ColumnRuns::default();
    set.set(1, 3, 1_u8);
    set.set(5, 6, 2);
    set.set(8, 9, 3);
    set.set(3, 8, 4);
    assert_eq!(runs(&set), [(1, 2, 1), (3, 8, 4), (9, 9, 3)]);
    set.set(1, 16_384, 9);
    assert_eq!(runs(&set), [(1, 16_384, 9)]);
}

#[test]
fn a_value_that_starts_at_the_first_column_and_ends_at_the_last_keeps_the_rest() {
    let mut set = ColumnRuns::default();
    set.set(1, 16_384, 3_u8);
    set.set(1, 1, 4);
    set.set(16_384, 16_384, 4);
    assert_eq!(runs(&set), [(1, 1, 4), (2, 16_383, 3), (16_384, 16_384, 4)]);
}

#[test]
fn the_value_may_be_an_option() {
    let mut set = ColumnRuns::default();
    set.set(2, 4, Some(1.5_f64));
    set.set(3, 3, None);
    assert_eq!(
        runs(&set),
        [(2, 2, Some(1.5)), (3, 3, None), (4, 4, Some(1.5))]
    );
}
