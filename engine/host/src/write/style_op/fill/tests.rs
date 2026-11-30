//! The `fill` of a `style`: the pattern it needs, its colors and each way it
//! is refused. The pointers are the ones inside the fill object.

use super::read;
use crate::write::fields::{Object, OpFault};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::{Color, Fill, PatternType};

fn fill(value: Value) -> Result<Fill, OpFault> {
    read(&Object::root(&value).unwrap())
}

fn fault(reason: OpReason, pointer: &str, hint: &str) -> Result<Fill, OpFault> {
    Err(OpFault::at(reason, pointer, hint))
}

#[test]
fn a_fill_is_a_pattern_with_the_colors_it_gives() {
    assert_eq!(
        fill(json!({"pattern": "solid", "foreground": "#102030", "background": {"theme": 2}})),
        Ok(Fill::Pattern {
            pattern: PatternType::Solid,
            foreground: Some(Color::Rgb([0xFF, 0x10, 0x20, 0x30])),
            background: Some(Color::Theme {
                index: 2,
                tint: None
            }),
        })
    );
    assert_eq!(
        fill(json!({"pattern": "none"})),
        Ok(Fill::Pattern {
            pattern: PatternType::None,
            foreground: None,
            background: None,
        })
    );
}

#[test]
fn each_pattern_is_spelled_in_camel_case() {
    let patterns = [
        ("none", PatternType::None),
        ("solid", PatternType::Solid),
        ("mediumGray", PatternType::MediumGray),
        ("darkGray", PatternType::DarkGray),
        ("lightGray", PatternType::LightGray),
        ("darkHorizontal", PatternType::DarkHorizontal),
        ("darkVertical", PatternType::DarkVertical),
        ("darkDown", PatternType::DarkDown),
        ("darkUp", PatternType::DarkUp),
        ("darkGrid", PatternType::DarkGrid),
        ("darkTrellis", PatternType::DarkTrellis),
        ("lightHorizontal", PatternType::LightHorizontal),
        ("lightVertical", PatternType::LightVertical),
        ("lightDown", PatternType::LightDown),
        ("lightUp", PatternType::LightUp),
        ("lightGrid", PatternType::LightGrid),
        ("lightTrellis", PatternType::LightTrellis),
        ("gray125", PatternType::Gray125),
        ("gray0625", PatternType::Gray0625),
    ];
    for (text, expected) in patterns {
        let Ok(Fill::Pattern { pattern, .. }) = fill(json!({"pattern": text})) else {
            panic!("{text}");
        };
        assert_eq!(pattern, expected, "{text}");
    }
}

#[test]
fn a_fill_is_refused_for_its_keys_pattern_and_colors() {
    assert_eq!(
        fill(json!({"foreground": "#000000"})),
        fault(OpReason::Required, "", "pattern")
    );
    assert_eq!(
        fill(json!({"pattern": "solid", "color": "#000000"})),
        fault(OpReason::UnknownKey, "/color", "")
    );
    assert_eq!(
        fill(json!({"pattern": 1})),
        fault(OpReason::WrongType, "/pattern", "a string")
    );
    assert_eq!(
        fill(json!({"pattern": "stripes"})),
        fault(OpReason::UnknownValue, "/pattern", "")
    );
    assert_eq!(
        fill(json!({"pattern": "dark_grid"})),
        fault(OpReason::UnknownValue, "/pattern", "darkGrid")
    );
    assert_eq!(
        fill(json!({"pattern": "solid", "foreground": "x"})),
        fault(OpReason::NotColor, "/foreground", "#RRGGBB")
    );
    assert_eq!(
        fill(json!({"pattern": "solid", "background": true})),
        fault(OpReason::WrongType, "/background", "a string or an object")
    );
}
