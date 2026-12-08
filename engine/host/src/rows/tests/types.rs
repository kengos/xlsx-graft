//! The column types and the tags: which JSON values each takes and what
//! each is read as.

use super::{decoded, one_cell, only, reason};
use crate::rows::{ColumnType, JsonKind, RowsJsonReason};
use serde_json::{Value, json};
use xlsx_graft_cell::{CellValue, Date, DateTime, Elapsed, ErrorValue, Time, ValueError};

fn mismatch(expected: ColumnType, found: JsonKind) -> RowsJsonReason {
    RowsJsonReason::Mismatch { expected, found }
}

#[test]
fn the_names_of_the_column_types_are_read_and_written_back() {
    for name in [
        "auto", "string", "number", "bool", "date", "time", "datetime", "duration",
    ] {
        let kind = ColumnType::from_name(name).unwrap();
        assert_eq!((kind.name(), kind.to_string()), (name, name.to_owned()));
    }
    assert_eq!(ColumnType::from_name("dateTime"), None);
    assert_eq!(ColumnType::from_name(""), None);
}

#[test]
fn an_auto_column_reads_a_string_a_number_and_a_boolean() {
    for column in [json!([]), json!([{}]), json!([{"type": "auto"}])] {
        for (cell, expected) in [
            (json!("a"), CellValue::String("a")),
            (json!(7), CellValue::Integer(7)),
            (json!(1.5), CellValue::Number(1.5)),
            (json!(false), CellValue::Bool(false)),
        ] {
            let value = one_cell(&column, &cell);
            assert_eq!(only(&decoded(&value)).unwrap().value, expected);
        }
    }
    let value = one_cell(&json!([]), &json!([1]));
    assert_eq!(reason(&value), mismatch(ColumnType::Auto, JsonKind::Array));
}

#[test]
fn a_typed_column_reads_only_the_json_kind_of_its_type() {
    let cases = [
        ("string", json!("007"), CellValue::String("007")),
        ("number", json!(3), CellValue::Integer(3)),
        ("number", json!(0.25), CellValue::Number(0.25)),
        ("bool", json!(true), CellValue::Bool(true)),
    ];
    for (name, cell, expected) in cases {
        let value = one_cell(&json!([{"type": name}]), &cell);
        assert_eq!(only(&decoded(&value)).unwrap().value, expected);
    }
    for (name, cell, found) in [
        ("string", json!(1), JsonKind::Number),
        ("string", json!(true), JsonKind::Bool),
        ("number", json!("1"), JsonKind::String),
        ("number", json!(true), JsonKind::Bool),
        ("bool", json!("true"), JsonKind::String),
        ("bool", json!(1), JsonKind::Number),
        ("date", json!(45000), JsonKind::Number),
        ("time", json!(true), JsonKind::Bool),
        ("datetime", json!([]), JsonKind::Array),
        ("duration", json!(1.5), JsonKind::Number),
    ] {
        let value = one_cell(&json!([{"type": name}]), &cell);
        assert_eq!(
            reason(&value),
            mismatch(ColumnType::from_name(name).unwrap(), found),
            "{name} {cell}"
        );
    }
}

#[test]
fn the_date_time_and_duration_columns_read_their_text() {
    let date = Date::from_iso("2024-02-29").unwrap();
    let time = Time::from_iso("08:30:15.25").unwrap();
    let date_time = DateTime::from_iso("2024-02-29T08:30").unwrap();
    let elapsed = Elapsed::from_clock_text("36:15:00").unwrap();
    for (name, text, expected) in [
        ("date", "2024-02-29", CellValue::Date(date)),
        ("time", "08:30:15.25", CellValue::Time(time)),
        (
            "datetime",
            "2024-02-29T08:30",
            CellValue::DateTime(date_time),
        ),
        ("duration", "36:15:00", CellValue::Elapsed(elapsed)),
    ] {
        let value = one_cell(&json!([{"type": name}]), &json!(text));
        assert_eq!(only(&decoded(&value)).unwrap().value, expected, "{name}");
    }
}

#[test]
fn a_text_that_is_not_the_date_or_time_it_stands_for_is_a_value_error() {
    for (name, text, error) in [
        ("date", "2024-1-1", ValueError::Form),
        ("date", "2023-02-29", ValueError::Range),
        ("time", "24:00", ValueError::Range),
        ("time", "8am", ValueError::Form),
        ("datetime", "2024-01-01", ValueError::Form),
        ("datetime", "2024-01-01T10:00Z", ValueError::Form),
        ("duration", "1:60", ValueError::Range),
        ("duration", "-1:00", ValueError::Form),
    ] {
        let value = one_cell(&json!([{"type": name}]), &json!(text));
        assert_eq!(
            reason(&value),
            RowsJsonReason::Value(error),
            "{name} {text}"
        );
    }
}

#[test]
fn a_tag_is_read_by_its_own_type_whatever_the_column_is() {
    let cases = [
        (json!({"string": "x"}), CellValue::String("x")),
        (json!({"number": 2}), CellValue::Integer(2)),
        (json!({"bool": true}), CellValue::Bool(true)),
        (
            json!({"date": "2024-01-02"}),
            CellValue::Date(Date::from_iso("2024-01-02").unwrap()),
        ),
        (
            json!({"time": "01:02"}),
            CellValue::Time(Time::from_iso("01:02").unwrap()),
        ),
        (
            json!({"datetime": "2024-01-02T01:02"}),
            CellValue::DateTime(DateTime::from_iso("2024-01-02T01:02").unwrap()),
        ),
        (
            json!({"duration": "100:00"}),
            CellValue::Elapsed(Elapsed::from_clock_text("100:00").unwrap()),
        ),
        (
            json!({"error": "#N/A"}),
            CellValue::Error(ErrorValue::NotAvailable),
        ),
        (
            json!({"error": "#GETTING_DATA"}),
            CellValue::Error(ErrorValue::GettingData),
        ),
    ];
    for column in [
        json!([]),
        json!([{"type": "bool"}]),
        json!([{"type": "date"}]),
    ] {
        for (cell, expected) in &cases {
            let value = one_cell(&column, cell);
            assert_eq!(only(&decoded(&value)).unwrap().value, *expected, "{cell}");
        }
    }
}

#[test]
fn a_tag_with_a_value_of_another_kind_or_an_unknown_error_is_refused() {
    for (cell, expected) in [
        (
            json!({"number": "1"}),
            mismatch(ColumnType::Number, JsonKind::String),
        ),
        (
            json!({"string": 1}),
            mismatch(ColumnType::String, JsonKind::Number),
        ),
        (
            json!({"date": 45000}),
            mismatch(ColumnType::Date, JsonKind::Number),
        ),
        (
            json!({"number": null}),
            mismatch(ColumnType::Number, JsonKind::Null),
        ),
        (
            json!({"error": 1}),
            mismatch(ColumnType::String, JsonKind::Number),
        ),
        (
            json!({"error": null}),
            mismatch(ColumnType::String, JsonKind::Null),
        ),
        (
            json!({"error": "#n/a"}),
            RowsJsonReason::Value(ValueError::Form),
        ),
        (
            json!({"date": "2024-13-01"}),
            RowsJsonReason::Value(ValueError::Range),
        ),
    ] {
        let value = one_cell(&json!([]), &cell);
        assert_eq!(reason(&value), expected, "{cell}");
    }
}

#[test]
fn a_tagged_cell_with_two_tags_or_an_unknown_tag_is_refused() {
    for cell in [
        json!({"string": "a", "number": 1}),
        json!({"string": "a", "number": 1, "style": "text1"}),
        json!({"value": 1, "error": "#N/A"}),
    ] {
        let value = one_cell(&json!([]), &cell);
        assert_eq!(reason(&value), RowsJsonReason::TagCount, "{cell}");
    }
    for tag in ["auto", "str", "Formula", "String", ""] {
        let value = one_cell(&json!([]), &json!({ tag: 1 }));
        assert_eq!(
            reason(&value),
            RowsJsonReason::UnknownKey(tag.into()),
            "{tag}"
        );
    }
}

#[test]
fn a_cell_with_only_a_style_is_empty_and_a_value_tag_reads_by_the_column() {
    let value = one_cell(&json!([]), &json!({"style": "text1"}));
    let batch = decoded(&value);
    let cell = only(&batch).unwrap();
    assert_eq!((cell.value, cell.style), (CellValue::Empty, Some(2)));

    let value = one_cell(&json!([]), &json!({}));
    let batch = decoded(&value);
    let cell = only(&batch).unwrap();
    assert_eq!((cell.value, cell.style), (CellValue::Empty, None));

    let value = one_cell(&json!([{"type": "date"}]), &json!({"value": "2024-01-02"}));
    assert_eq!(
        only(&decoded(&value)).unwrap().value,
        CellValue::Date(Date::from_iso("2024-01-02").unwrap())
    );

    let value = one_cell(
        &json!([{"type": "date", "style": "date1"}]),
        &json!({"value": null}),
    );
    let batch = decoded(&value);
    let cell = only(&batch).unwrap();
    assert_eq!((cell.value, cell.style), (CellValue::Empty, Some(1)));

    for inner in [json!({}), json!([])] {
        let value = one_cell(&json!([]), &json!({ "value": inner }));
        assert!(matches!(reason(&value), RowsJsonReason::Mismatch { .. }));
    }
}

#[test]
fn a_null_cell_is_not_written_even_in_a_typed_column() {
    let value: Value = one_cell(&json!([{"type": "date"}]), &json!(null));
    assert!(only(&decoded(&value)).is_none());
}
