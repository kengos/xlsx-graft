//! The counting of `scan` on its own: a number past 2147483647 (the largest
//! `cm`, and `t` of an `rc`, MS-OI29500 on ECMA-376-1:2016 §18.3.1.4, note d,
//! and on §18.9.15) is not given.

use crate::metadata::scan::{Change, Info, MAX_NUMBER, number_and_change};

fn info(children: u32) -> Info {
    Info {
        index: 0,
        count_attr: true,
        children,
        found: None,
    }
}

#[test]
fn a_number_past_i32_max_is_not_counted() {
    let mut full = info(i32::MAX.unsigned_abs());
    assert_eq!(full.push(), None);
    let mut room = info(i32::MAX.unsigned_abs() - 1);
    assert_eq!(room.push(), Some(i32::MAX.unsigned_abs()));
    let mut past = info(u32::MAX);
    assert_eq!(past.push(), None);
}

#[test]
fn an_element_with_i32_max_children_gives_no_number_but_one_less_does() {
    let max = i32::MAX.unsigned_abs();
    let missing = Change::Insert { before: 0 };
    assert_eq!(number_and_change(Some(&info(max)), 1, missing), None);
    assert_eq!(number_and_change(Some(&info(max)), 0, missing), None);
    assert_eq!(number_and_change(Some(&info(u32::MAX)), 1, missing), None);
    let number = number_and_change(Some(&info(max - 1)), 1, missing);
    assert_eq!(
        number,
        Some((
            max,
            Some(Change::Append {
                child: 0,
                count: Some(max)
            })
        ))
    );
}

#[test]
fn the_largest_number_is_2147483647() {
    assert_eq!(MAX_NUMBER, 2_147_483_647);
}

#[test]
fn an_element_that_is_not_there_gets_the_offset_and_the_insert() {
    let missing = Change::Insert { before: 3 };
    assert_eq!(
        number_and_change(None, 0, missing),
        Some((0, Some(missing)))
    );
    assert_eq!(
        number_and_change(None, 1, missing),
        Some((1, Some(missing)))
    );
}

#[test]
fn an_element_whose_number_is_found_is_left_as_it_is() {
    let mut found = info(4);
    found.found = Some(2);
    assert_eq!(
        number_and_change(Some(&found), 1, Change::Insert { before: 0 }),
        Some((2, None))
    );
}

#[test]
fn an_element_without_a_count_attribute_is_appended_to_with_no_count() {
    let mut bare = info(2);
    bare.count_attr = false;
    let number = number_and_change(Some(&bare), 0, Change::Insert { before: 0 });
    assert_eq!(
        number,
        Some((
            2,
            Some(Change::Append {
                child: 0,
                count: None
            })
        ))
    );
}
