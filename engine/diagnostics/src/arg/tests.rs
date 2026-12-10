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

#[test]
fn row_args_write_each_number_under_its_own_key_and_leave_out_the_ones_that_are_none() {
    use super::RowArgs;
    use serde_json::{Value, json};
    let args = |rows: RowArgs| {
        let mut out = serde_json::Serializer::new(Vec::new());
        let mut map = serde::Serializer::serialize_map(&mut out, None).unwrap();
        super::entry(&mut map, "rows", &Box::new(rows)).unwrap();
        serde::ser::SerializeMap::end(map).unwrap();
        serde_json::from_slice::<Value>(&out.into_inner()).unwrap()
    };
    let all = RowArgs {
        row: OptionalNumber(Some(3)),
        last_row: OptionalNumber(Some(5)),
        last_column: OptionalNumber(Some(2)),
        first_row: OptionalNumber(Some(1)),
    };
    assert_eq!(
        args(all),
        json!({"row": 3, "lastRow": 5, "lastColumn": 2, "firstRow": 1})
    );
    assert_eq!(args(RowArgs::default()), json!({}));
    let some = RowArgs {
        first_row: OptionalNumber(Some(1)),
        ..RowArgs::default()
    };
    assert_eq!(args(some), json!({"firstRow": 1}));
    // `Display` exists only because `ArgValue` requires it; no message uses
    // its text. This line covers it.
    assert_eq!(all.to_string(), "3 5 2 1");
    assert_eq!(
        serde_json::to_value(all).unwrap(),
        json!({"row": 3, "lastRow": 5, "lastColumn": 2, "firstRow": 1})
    );
}
