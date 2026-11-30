//! The `border` of a `style`: its sides, their styles and colors, the
//! diagonals and each way it is refused. The pointers are the ones inside the
//! border object.

use super::read;
use crate::write::fields::{Object, OpFault};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::{Border, BorderSide, BorderStyle, Color};

fn border(value: Value) -> Result<Border, OpFault> {
    read(&Object::root(&value).unwrap())
}

fn fault(reason: OpReason, pointer: &str, hint: &str) -> Result<Border, OpFault> {
    Err(OpFault::at(reason, pointer, hint))
}

#[test]
fn every_side_and_the_diagonals_are_read() {
    let side = |style, color| {
        Some(BorderSide {
            style,
            color: Some(Color::Rgb([0xFF, 0, 0, color])),
        })
    };
    let value = json!({
        "left": {"style": "thin", "color": "#000001"},
        "right": {"style": "thick", "color": "#000002"},
        "top": {"style": "hair", "color": "#000003"},
        "bottom": {"style": "double", "color": "#000004"},
        "diagonal": {"style": "dotted"},
        "diagonalUp": true,
        "diagonalDown": false
    });
    assert_eq!(
        border(value),
        Ok(Border {
            left: side(BorderStyle::Thin, 1),
            right: side(BorderStyle::Thick, 2),
            top: side(BorderStyle::Hair, 3),
            bottom: side(BorderStyle::Double, 4),
            diagonal: Some(BorderSide {
                style: BorderStyle::Dotted,
                color: None
            }),
            diagonal_up: Some(true),
            diagonal_down: Some(false),
        })
    );
    assert_eq!(border(json!({})), Ok(Border::default()));
}

#[test]
fn each_border_style_is_spelled_in_camel_case() {
    let styles = [
        ("none", BorderStyle::None),
        ("thin", BorderStyle::Thin),
        ("medium", BorderStyle::Medium),
        ("dashed", BorderStyle::Dashed),
        ("dotted", BorderStyle::Dotted),
        ("thick", BorderStyle::Thick),
        ("double", BorderStyle::Double),
        ("hair", BorderStyle::Hair),
        ("mediumDashed", BorderStyle::MediumDashed),
        ("dashDot", BorderStyle::DashDot),
        ("mediumDashDot", BorderStyle::MediumDashDot),
        ("dashDotDot", BorderStyle::DashDotDot),
        ("mediumDashDotDot", BorderStyle::MediumDashDotDot),
        ("slantDashDot", BorderStyle::SlantDashDot),
    ];
    for (text, expected) in styles {
        let side = border(json!({"top": {"style": text}})).unwrap().top;
        assert_eq!(side.map(|side| side.style), Some(expected), "{text}");
    }
}

#[test]
fn a_border_is_refused_for_its_keys_sides_and_colors() {
    assert_eq!(
        border(json!({"middle": {"style": "thin"}})),
        fault(OpReason::UnknownKey, "/middle", "")
    );
    assert_eq!(
        border(json!({"left": "thin"})),
        fault(OpReason::WrongType, "/left", "an object")
    );
    assert_eq!(
        border(json!({"left": {}})),
        fault(OpReason::Required, "/left", "style")
    );
    assert_eq!(
        border(json!({"left": {"style": "thin", "width": 1}})),
        fault(OpReason::UnknownKey, "/left/width", "")
    );
    assert_eq!(
        border(json!({"bottom": {"style": "wavy"}})),
        fault(OpReason::UnknownValue, "/bottom/style", "")
    );
    assert_eq!(
        border(json!({"bottom": {"style": "dash_dot"}})),
        fault(OpReason::UnknownValue, "/bottom/style", "dashDot")
    );
    assert_eq!(
        border(json!({"top": {"style": "thin", "color": "red"}})),
        fault(OpReason::NotColor, "/top/color", "#RRGGBB")
    );
    assert_eq!(
        border(json!({"diagonalUp": "yes"})),
        fault(OpReason::WrongType, "/diagonalUp", "a boolean")
    );
}
