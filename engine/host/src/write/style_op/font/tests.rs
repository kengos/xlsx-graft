//! The `font` of a `style`: each key it takes and each way it is refused. The
//! pointers are the ones inside the font object.

use super::read;
use crate::write::fields::{Object, OpFault};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::{Color, Font, Underline, VerticalAlign};

fn font(value: Value) -> Result<Font, OpFault> {
    read(&Object::root(&value).unwrap())
}

fn fault(reason: OpReason, pointer: &str, hint: &str) -> Result<Font, OpFault> {
    Err(OpFault::at(reason, pointer, hint))
}

#[test]
fn a_font_without_keys_states_nothing() {
    assert_eq!(font(json!({})), Ok(Font::default()));
}

#[test]
fn every_key_of_a_font_is_read() {
    let value = json!({
        "name": "Yu Gothic", "size": 11.5, "bold": true, "italic": false,
        "strike": true, "underline": "doubleAccounting", "color": "#FF0000",
        "verticalAlign": "superscript"
    });
    assert_eq!(
        font(value),
        Ok(Font {
            name: Some("Yu Gothic".to_owned()),
            size: Some(11.5),
            bold: Some(true),
            italic: Some(false),
            strike: Some(true),
            underline: Some(Underline::DoubleAccounting),
            color: Some(Color::Rgb([0xFF, 0xFF, 0, 0])),
            vertical_align: Some(VerticalAlign::Superscript),
        })
    );
}

#[test]
fn each_underline_and_vertical_align_is_spelled_in_camel_case() {
    let underlines = [
        ("none", Underline::None),
        ("single", Underline::Single),
        ("double", Underline::Double),
        ("singleAccounting", Underline::SingleAccounting),
        ("doubleAccounting", Underline::DoubleAccounting),
    ];
    for (text, expected) in underlines {
        assert_eq!(
            font(json!({"underline": text})).unwrap().underline,
            Some(expected)
        );
    }
    let aligns = [
        ("baseline", VerticalAlign::Baseline),
        ("superscript", VerticalAlign::Superscript),
        ("subscript", VerticalAlign::Subscript),
    ];
    for (text, expected) in aligns {
        assert_eq!(
            font(json!({"verticalAlign": text})).unwrap().vertical_align,
            Some(expected)
        );
    }
}

#[test]
fn the_sizes_1_and_409_are_the_ends_of_the_range() {
    assert_eq!(font(json!({"size": 1})).unwrap().size, Some(1.0));
    assert_eq!(font(json!({"size": 409})).unwrap().size, Some(409.0));
}

#[test]
fn a_font_is_refused_for_its_keys_types_and_ranges() {
    let range = |key: &str, hint: &str| fault(OpReason::OutOfRange, key, hint);
    assert_eq!(
        font(json!({"face": "x"})),
        fault(OpReason::UnknownKey, "/face", "")
    );
    assert_eq!(
        font(json!({"vertical_align": "baseline"})),
        fault(OpReason::UnknownKey, "/vertical_align", "verticalAlign")
    );
    assert_eq!(
        font(json!({"bold": 1})),
        fault(OpReason::WrongType, "/bold", "a boolean")
    );
    assert_eq!(
        font(json!({"size": "11"})),
        fault(OpReason::WrongType, "/size", "a number")
    );
    assert_eq!(
        font(json!({"name": 1})),
        fault(OpReason::WrongType, "/name", "a string")
    );
    let name = "a name of one or more characters XML 1.0 can hold";
    assert_eq!(font(json!({"name": ""})), range("/name", name));
    assert_eq!(font(json!({"name": "a\u{1}b"})), range("/name", name));
    for size in [0.99, 409.5, -1.0] {
        assert_eq!(font(json!({"size": size})), range("/size", "1 to 409"));
    }
    assert_eq!(
        font(json!({"underline": "wavy"})),
        fault(OpReason::UnknownValue, "/underline", "")
    );
    assert_eq!(
        font(json!({"underline": "single_accounting"})),
        fault(OpReason::UnknownValue, "/underline", "singleAccounting")
    );
    assert_eq!(
        font(json!({"verticalAlign": "up"})),
        fault(OpReason::UnknownValue, "/verticalAlign", "")
    );
    assert_eq!(
        font(json!({"color": "red"})),
        fault(OpReason::NotColor, "/color", "#RRGGBB")
    );
    assert_eq!(
        font(json!({"color": {"theme": 1, "tint": 2}})),
        fault(OpReason::OutOfRange, "/color/tint", "-1 to 1")
    );
}
