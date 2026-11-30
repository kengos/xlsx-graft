//! The `alignment` of a `style`: each key it takes and each way it is
//! refused. The pointers are the ones inside the alignment object.

use super::read;
use crate::write::fields::{Object, OpFault};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::{Alignment, HorizontalAlignment, VerticalAlignment};

fn alignment(value: Value) -> Result<Alignment, OpFault> {
    read(&Object::root(&value).unwrap())
}

fn fault(reason: OpReason, pointer: &str, hint: &str) -> Result<Alignment, OpFault> {
    Err(OpFault::at(reason, pointer, hint))
}

#[test]
fn every_key_of_an_alignment_is_read() {
    let value = json!({
        "horizontal": "centerContinuous", "vertical": "distributed",
        "wrapText": true, "shrinkToFit": false, "indent": 4294967295u64,
        "textRotation": 255
    });
    assert_eq!(
        alignment(value),
        Ok(Alignment {
            horizontal: Some(HorizontalAlignment::CenterContinuous),
            vertical: Some(VerticalAlignment::Distributed),
            wrap_text: Some(true),
            shrink_to_fit: Some(false),
            indent: Some(u32::MAX),
            text_rotation: Some(255),
        })
    );
    assert_eq!(alignment(json!({})), Ok(Alignment::default()));
}

#[test]
fn each_horizontal_and_vertical_alignment_is_spelled_in_camel_case() {
    let horizontals = [
        ("general", HorizontalAlignment::General),
        ("left", HorizontalAlignment::Left),
        ("center", HorizontalAlignment::Center),
        ("right", HorizontalAlignment::Right),
        ("fill", HorizontalAlignment::Fill),
        ("justify", HorizontalAlignment::Justify),
        ("centerContinuous", HorizontalAlignment::CenterContinuous),
        ("distributed", HorizontalAlignment::Distributed),
    ];
    for (text, expected) in horizontals {
        let found = alignment(json!({"horizontal": text})).unwrap().horizontal;
        assert_eq!(found, Some(expected), "{text}");
    }
    let verticals = [
        ("top", VerticalAlignment::Top),
        ("center", VerticalAlignment::Center),
        ("bottom", VerticalAlignment::Bottom),
        ("justify", VerticalAlignment::Justify),
        ("distributed", VerticalAlignment::Distributed),
    ];
    for (text, expected) in verticals {
        let found = alignment(json!({"vertical": text})).unwrap().vertical;
        assert_eq!(found, Some(expected), "{text}");
    }
}

#[test]
fn a_text_rotation_is_0_to_180_or_255() {
    for degrees in [0u8, 90, 180, 255] {
        let found = alignment(json!({"textRotation": degrees})).unwrap();
        assert_eq!(found.text_rotation, Some(degrees));
    }
    for degrees in [181, 254, 256, 1000] {
        assert_eq!(
            alignment(json!({"textRotation": degrees})),
            fault(OpReason::OutOfRange, "/textRotation", "0 to 180, or 255"),
            "{degrees}"
        );
    }
}

#[test]
fn an_alignment_is_refused_for_its_keys_types_and_indent() {
    assert_eq!(
        alignment(json!({"angle": 1})),
        fault(OpReason::UnknownKey, "/angle", "")
    );
    assert_eq!(
        alignment(json!({"wrapText": "yes"})),
        fault(OpReason::WrongType, "/wrapText", "a boolean")
    );
    assert_eq!(
        alignment(json!({"shrinkToFit": 1})),
        fault(OpReason::WrongType, "/shrinkToFit", "a boolean")
    );
    assert_eq!(
        alignment(json!({"indent": -1})),
        fault(OpReason::WrongType, "/indent", "an integer")
    );
    assert_eq!(
        alignment(json!({"indent": 4294967296u64})),
        fault(OpReason::OutOfRange, "/indent", "0 to 4294967295")
    );
    assert_eq!(
        alignment(json!({"textRotation": 1.5})),
        fault(OpReason::WrongType, "/textRotation", "an integer")
    );
    assert_eq!(
        alignment(json!({"horizontal": "middle"})),
        fault(OpReason::UnknownValue, "/horizontal", "")
    );
    assert_eq!(
        alignment(json!({"horizontal": "center_continuous"})),
        fault(OpReason::UnknownValue, "/horizontal", "centerContinuous")
    );
    assert_eq!(
        alignment(json!({"vertical": "middle"})),
        fault(OpReason::UnknownValue, "/vertical", "")
    );
}
