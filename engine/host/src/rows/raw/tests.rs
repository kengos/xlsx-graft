//! A cell, a column and a number made from a `serde_json::Value`, which is how
//! the JSON of a `cell` op is read.

use super::{RawCell, RawNumber, RawScalar, RawTagged};
use crate::rows::JsonKind;
use serde_json::json;
use std::borrow::Cow;

#[test]
fn a_number_is_the_kind_of_number_the_parser_read() {
    for (value, expected) in [
        (json!(5), RawNumber::Pos(5)),
        (json!(-5), RawNumber::Neg(-5)),
        (json!(1.5), RawNumber::Float(1.5)),
        (json!(u64::MAX), RawNumber::Pos(u64::MAX)),
        (json!(i64::MIN), RawNumber::Neg(i64::MIN)),
    ] {
        let RawScalar::Number(number) = RawScalar::of(&value) else {
            panic!("not a number: {value}");
        };
        assert_eq!(number, expected, "{value}");
    }
    assert_eq!(RawNumber::from_i64(7), RawNumber::Pos(7));
    assert_eq!(RawNumber::from_i64(-7), RawNumber::Neg(-7));
}

#[test]
fn a_number_is_an_integer_in_the_range_that_holds_it_and_always_a_float() {
    assert_eq!(RawNumber::Pos(5).as_i64(), Some(5));
    assert_eq!(RawNumber::Pos(u64::MAX).as_i64(), None);
    assert_eq!(RawNumber::Neg(-5).as_i64(), Some(-5));
    assert_eq!(RawNumber::Float(1.0).as_i64(), None);
    assert_eq!(RawNumber::Pos(5).as_u64(), Some(5));
    assert_eq!(RawNumber::Neg(-5).as_u64(), None);
    assert_eq!(RawNumber::Float(5.0).as_u64(), None);
    assert!((RawNumber::Pos(3).as_f64() - 3.0).abs() < f64::EPSILON);
    assert!((RawNumber::Neg(-3).as_f64() + 3.0).abs() < f64::EPSILON);
    assert!((RawNumber::Float(0.5).as_f64() - 0.5).abs() < f64::EPSILON);
}

#[test]
fn a_value_is_a_scalar_with_its_kind_and_text() {
    let cases = [
        (json!(null), JsonKind::Null),
        (json!(true), JsonKind::Bool),
        (json!(1), JsonKind::Number),
        (json!("a"), JsonKind::String),
        (json!([1, {"a": 2}]), JsonKind::Array),
        (json!({"a": [1]}), JsonKind::Object),
    ];
    for (value, kind) in cases {
        assert_eq!(RawScalar::of(&value).kind(), kind, "{value}");
    }
    assert_eq!(RawScalar::of(&json!("a")).as_str(), Some("a"));
    assert_eq!(RawScalar::of(&json!(1)).as_str(), None);
}

#[test]
fn a_cell_is_plain_or_a_tagged_object_with_its_style_and_its_first_tag() {
    assert_eq!(RawCell::of(&json!(null)), RawCell::Plain(RawScalar::Null));
    assert_eq!(RawCell::of(&json!([1])), RawCell::Plain(RawScalar::Array));
    let value = json!({"style": "S", "string": "a"});
    let tagged = RawCell::of(&value);
    assert_eq!(
        tagged,
        RawCell::Tagged(RawTagged {
            style: Some(RawScalar::Str(Cow::Borrowed("S"))),
            tag: Some((Cow::Borrowed("string"), RawScalar::Str(Cow::Borrowed("a")))),
            many_tags: false,
            ..RawTagged::default()
        })
    );
    let value = json!({"number": [1], "bool": {"a": 1}});
    let RawCell::Tagged(many) = RawCell::of(&value) else {
        panic!("not tagged");
    };
    assert!(many.many_tags);
    assert_eq!(many.tag.unwrap().1, RawScalar::Object);
    assert_eq!(many.style, None);
}

#[test]
fn a_tagged_object_keeps_its_result_its_array_and_the_formula_prepared() {
    let value = json!({"formula": "SUM(A1)", "result": 1, "array": "A1:B2", "style": "S"});
    let RawCell::Tagged(tagged) = RawCell::of(&value) else {
        panic!("not tagged");
    };
    assert_eq!(tagged.result, Some(RawScalar::Number(RawNumber::Pos(1))));
    assert_eq!(tagged.array, Some(RawScalar::Str(Cow::Borrowed("A1:B2"))));
    assert_eq!(tagged.style, Some(RawScalar::Str(Cow::Borrowed("S"))));
    assert_eq!(tagged.prepared.unwrap().unwrap().text, "SUM(A1)");
    let value = json!({"formula": "=A1"});
    let RawCell::Tagged(tagged) = RawCell::of(&value) else {
        panic!("not tagged");
    };
    assert!(tagged.prepared.unwrap().is_err());
    let value = json!({"formula": 5});
    let RawCell::Tagged(tagged) = RawCell::of(&value) else {
        panic!("not tagged");
    };
    assert!(tagged.prepared.is_none());
    let value = json!({"string": "SUM(A1)"});
    let RawCell::Tagged(tagged) = RawCell::of(&value) else {
        panic!("not tagged");
    };
    assert!(tagged.prepared.is_none());
}
