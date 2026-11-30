//! A color read from a string or a theme object: the forms it takes and each
//! way it is refused, with its place in the op.

use super::read;
use crate::write::fields::{Object, OpFault};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::Color;

fn color(value: Value) -> Result<Option<Color>, OpFault> {
    let wrapper = json!({"color": value});
    read(&Object::root(&wrapper).unwrap(), "color")
}

fn fault(reason: OpReason, pointer: &str, hint: &str) -> Result<Option<Color>, OpFault> {
    Err(OpFault::at(reason, pointer, hint))
}

#[test]
fn a_color_that_is_not_there_is_none() {
    let wrapper = json!({});
    assert_eq!(read(&Object::root(&wrapper).unwrap(), "color"), Ok(None));
}

#[test]
fn a_hash_and_six_hex_digits_of_either_case_is_an_opaque_rgb_color() {
    assert_eq!(
        color(json!("#12abCD")),
        Ok(Some(Color::Rgb([0xFF, 0x12, 0xAB, 0xCD])))
    );
    assert_eq!(
        color(json!("#000000")),
        Ok(Some(Color::Rgb([0xFF, 0, 0, 0])))
    );
}

#[test]
fn a_string_of_another_form_is_not_a_color() {
    for text in [
        "red",
        "",
        "#",
        "#12345",
        "#1234567",
        "123456",
        "#GGGGGG",
        "#+12345",
        "#1234\u{e9}",
    ] {
        assert_eq!(
            color(json!(text)),
            fault(OpReason::NotColor, "/color", "#RRGGBB"),
            "{text}"
        );
    }
}

#[test]
fn a_theme_object_is_a_theme_color_with_an_optional_tint() {
    assert_eq!(
        color(json!({"theme": 3})),
        Ok(Some(Color::Theme {
            index: 3,
            tint: None
        }))
    );
    assert_eq!(
        color(json!({"theme": 11, "tint": -1})),
        Ok(Some(Color::Theme {
            index: 11,
            tint: Some(-1.0)
        }))
    );
    assert_eq!(
        color(json!({"theme": 0, "tint": 1})),
        Ok(Some(Color::Theme {
            index: 0,
            tint: Some(1.0)
        }))
    );
}

#[test]
fn a_theme_object_is_refused_for_its_keys_and_its_ranges() {
    assert_eq!(
        color(json!({})),
        fault(OpReason::Required, "/color", "theme")
    );
    assert_eq!(
        color(json!({"theme": 1, "alpha": 1})),
        fault(OpReason::UnknownKey, "/color/alpha", "")
    );
    assert_eq!(
        color(json!({"theme": "1"})),
        fault(OpReason::WrongType, "/color/theme", "an integer")
    );
    assert_eq!(
        color(json!({"theme": 12})),
        fault(OpReason::OutOfRange, "/color/theme", "0 to 11")
    );
    assert_eq!(
        color(json!({"theme": 1, "tint": "x"})),
        fault(OpReason::WrongType, "/color/tint", "a number")
    );
    for tint in [1.5, -1.5] {
        assert_eq!(
            color(json!({"theme": 1, "tint": tint})),
            fault(OpReason::OutOfRange, "/color/tint", "-1 to 1"),
            "{tint}"
        );
    }
}

#[test]
fn a_value_that_is_neither_a_string_nor_an_object_is_the_wrong_type() {
    for value in [json!(1), json!(true), json!(null), json!([])] {
        assert_eq!(
            color(value.clone()),
            fault(OpReason::WrongType, "/color", "a string or an object"),
            "{value}"
        );
    }
}
