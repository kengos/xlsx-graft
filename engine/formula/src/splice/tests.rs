//! Tests for `Splice`: the order of the pieces, a replacement skipped for
//! overlap, an insert, the text when nothing was replaced, and a span past
//! the text, which never panics.

use super::Splice;
use crate::Span;

fn span(start: usize, end: usize) -> Span {
    Span { start, end }
}

#[test]
fn replacements_in_ascending_order_are_put_between_the_text_that_stays() {
    let mut splice = Splice::new("ab-cd-ef");
    assert!(splice.replace(span(0, 2), "X"));
    assert!(splice.replace(span(3, 5), "YY"));
    assert!(splice.replace(span(6, 8), ""));
    assert_eq!(splice.finish(), "X-YY-");
}

#[test]
fn a_span_starting_inside_the_last_replaced_span_is_skipped_and_covered() {
    let mut splice = Splice::new("abcdef");
    assert!(!splice.covers(span(1, 2)));
    assert!(splice.replace(span(1, 4), "X"));
    assert!(splice.covers(span(2, 3)));
    assert!(!splice.replace(span(2, 3), "never"));
    assert!(!splice.covers(span(4, 5)));
    assert!(splice.replace(span(4, 5), "Y"));
    assert_eq!(splice.finish(), "aXYf");
}

#[test]
fn a_span_starting_where_the_last_one_ended_is_not_covered() {
    let mut splice = Splice::new("abcd");
    assert!(splice.replace(span(0, 2), "X"));
    assert!(!splice.covers(span(2, 4)));
    assert!(splice.replace(span(2, 4), "Y"));
    assert_eq!(splice.finish(), "XY");
}

#[test]
fn a_span_of_no_width_inserts() {
    let mut splice = Splice::new("abcd");
    assert!(splice.replace(span(2, 2), "_"));
    assert!(splice.replace(span(2, 3), "X"));
    assert_eq!(splice.finish(), "ab_Xd");
}

#[test]
fn nothing_replaced_gives_the_text_as_it_is() {
    assert_eq!(Splice::new("a+é").finish(), "a+é");
    assert_eq!(Splice::new("").finish(), "");
}

#[test]
fn a_span_past_the_text_does_not_panic() {
    let mut splice = Splice::new("ab");
    assert!(splice.replace(span(5, 9), "X"));
    let _text = splice.finish();
}
