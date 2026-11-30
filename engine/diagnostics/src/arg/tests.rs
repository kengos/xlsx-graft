//! Unit tests for the argument wire keys.

use super::{ArgValue, OptionalNumber, wire_key};

#[test]
fn a_one_word_field_keeps_its_name() {
    assert_eq!(wire_key("dropped"), "dropped");
}

#[test]
fn a_snake_case_field_becomes_camel_case() {
    assert_eq!(wire_key("relationship_id"), "relationshipId");
    assert_eq!(wire_key("max_entry_name_bytes"), "maxEntryNameBytes");
}

#[test]
fn an_optional_number_prints_and_serializes_as_its_number_or_as_nothing() {
    assert_eq!(OptionalNumber(Some(7)).to_string(), "7");
    assert_eq!(OptionalNumber(None).to_string(), "");
    assert_eq!(
        serde_json::to_string(&OptionalNumber(Some(u64::MAX))).unwrap(),
        "18446744073709551615"
    );
    assert!(OptionalNumber(None).absent());
    assert!(!OptionalNumber(Some(0)).absent());
}

#[test]
fn every_argument_type_but_optional_number_is_written_into_args() {
    assert!(!5u64.absent());
    assert!(!false.absent());
}
