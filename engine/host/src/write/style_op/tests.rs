//! The `style` op read from its JSON: the keys it takes, the name it needs,
//! and the places of the faults inside its groups.

use super::{Declared, read};
use crate::write::fields::OpFault;
use crate::write::op;
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::{
    Alignment, Border, BorderSide, BorderStyle, Color, Fill, Font, HorizontalAlignment,
    PatternType, Protection, Style,
};

fn declared(value: &Value) -> Result<Declared, OpFault> {
    read(&op::read(1, value.to_string().into_bytes()).unwrap())
}

fn refused(value: &Value) -> OpFault {
    declared(value).unwrap_err()
}

fn fault(reason: OpReason, pointer: &str, hint: &str) -> OpFault {
    OpFault::at(reason, pointer, hint)
}

#[test]
fn a_style_with_only_a_name_declares_a_style_that_states_nothing() {
    let found = declared(&json!({"op": "style", "name": "Plain"})).unwrap();
    assert_eq!(found.name, "Plain");
    assert_eq!(found.style, Style::default());
}

#[test]
fn every_group_of_a_style_is_read_into_the_style() {
    let value = json!({
        "op": "style", "name": "Head",
        "font": {"bold": true},
        "fill": {"pattern": "solid", "foreground": "#FFFF00"},
        "border": {"bottom": {"style": "thin"}},
        "numberFormat": "0.00",
        "alignment": {"horizontal": "center"},
        "protection": {"locked": false, "hidden": true}
    });
    let found = declared(&value).unwrap();
    assert_eq!(found.name, "Head");
    assert_eq!(
        found.style,
        Style {
            font: Some(Font {
                bold: Some(true),
                ..Font::default()
            }),
            fill: Some(Fill::Pattern {
                pattern: PatternType::Solid,
                foreground: Some(Color::Rgb([0xFF, 0xFF, 0xFF, 0])),
                background: None,
            }),
            border: Some(Border {
                bottom: Some(BorderSide {
                    style: BorderStyle::Thin,
                    color: None
                }),
                ..Border::default()
            }),
            number_format: Some("0.00".to_owned()),
            alignment: Some(Alignment {
                horizontal: Some(HorizontalAlignment::Center),
                ..Alignment::default()
            }),
            protection: Some(Protection {
                locked: Some(false),
                hidden: Some(true)
            }),
        }
    );
}

#[test]
fn a_protection_may_give_one_of_its_keys() {
    let found = declared(&json!({"op": "style", "name": "A", "protection": {}})).unwrap();
    assert_eq!(found.style.protection, Some(Protection::default()));
}

#[test]
fn the_name_is_needed_a_string_and_of_one_or_more_characters() {
    assert_eq!(
        refused(&json!({"op": "style"})),
        fault(OpReason::Required, "", "name")
    );
    assert_eq!(
        refused(&json!({"op": "style", "name": 1})),
        fault(OpReason::WrongType, "/name", "a string")
    );
    assert_eq!(
        refused(&json!({"op": "style", "name": ""})),
        fault(
            OpReason::OutOfRange,
            "/name",
            "a name of one or more characters"
        )
    );
}

#[test]
fn a_key_the_op_does_not_take_is_refused_in_the_op_and_in_each_group() {
    let cases = [
        (
            json!({"op": "style", "name": "A", "colour": 1}),
            "/colour",
            "",
        ),
        (
            json!({"op": "style", "name": "A", "protection": {"locked": true, "lock": 1}}),
            "/protection/lock",
            "",
        ),
        (
            json!({"op": "style", "name": "A", "number_format": "0"}),
            "/number_format",
            "numberFormat",
        ),
    ];
    for (value, pointer, hint) in cases {
        assert_eq!(
            refused(&value),
            fault(OpReason::UnknownKey, pointer, hint),
            "{value}"
        );
    }
}

#[test]
fn a_fault_inside_a_group_is_at_its_place_in_the_op() {
    let cases = [
        (
            json!({"font": 1}),
            OpReason::WrongType,
            "/font",
            "an object",
        ),
        (
            json!({"font": {"size": 410}}),
            OpReason::OutOfRange,
            "/font/size",
            "1 to 409",
        ),
        (
            json!({"font": {"color": {"theme": 1, "tint": 2}}}),
            OpReason::OutOfRange,
            "/font/color/tint",
            "-1 to 1",
        ),
        (
            json!({"fill": {"foreground": "#000000"}}),
            OpReason::Required,
            "/fill",
            "pattern",
        ),
        (
            json!({"fill": {"pattern": "solid", "background": "x"}}),
            OpReason::NotColor,
            "/fill/background",
            "#RRGGBB",
        ),
        (
            json!({"border": {"left": {"color": "#000000"}}}),
            OpReason::Required,
            "/border/left",
            "style",
        ),
        (
            json!({"border": {"left": {"style": "x"}}}),
            OpReason::UnknownValue,
            "/border/left/style",
            "",
        ),
        (
            json!({"alignment": {"textRotation": 181}}),
            OpReason::OutOfRange,
            "/alignment/textRotation",
            "0 to 180, or 255",
        ),
        (
            json!({"protection": {"hidden": "no"}}),
            OpReason::WrongType,
            "/protection/hidden",
            "a boolean",
        ),
        (
            json!({"numberFormat": 1}),
            OpReason::WrongType,
            "/numberFormat",
            "a string",
        ),
        (
            json!({"numberFormat": ""}),
            OpReason::OutOfRange,
            "/numberFormat",
            "a format code of one or more characters XML 1.0 can hold",
        ),
        (
            json!({"numberFormat": "0\u{0}"}),
            OpReason::OutOfRange,
            "/numberFormat",
            "a format code of one or more characters XML 1.0 can hold",
        ),
    ];
    for (group, reason, pointer, hint) in cases {
        let mut value = json!({"op": "style", "name": "A"});
        value
            .as_object_mut()
            .unwrap()
            .extend(group.as_object().unwrap().clone());
        assert_eq!(refused(&value), fault(reason, pointer, hint), "{value}");
    }
}
