//! The documents that are read: the definitions and the params as they were
//! written, and params that hold nothing.

use super::read;
use serde_json::json;
use xlsx_graft_template::DataLimits;

const ORDER: &str = "\
type: object
properties:
  order:
    type: object
    properties:
      code: { type: string }
      total: { type: number, format: currency, minimum: 0 }
";

#[test]
fn both_documents_are_read_with_no_diagnostic() {
    let params = br#"{"order":{"code":"A-1","total":100}}"#;
    let (data, diagnostics) = read(Some(ORDER.as_bytes()), params, &DataLimits::default());
    assert_eq!(diagnostics, json!([]));
    let data = data.unwrap();
    assert_eq!(
        data.params(),
        &json!({"order": {"code": "A-1", "total": 100}})
    );
    let order = &data.definitions().unwrap().properties["order"];
    assert_eq!(
        order.properties.keys().collect::<Vec<_>>(),
        ["code", "total"]
    );
    assert_eq!(order.properties["total"].minimum, Some(0.0));
}

#[test]
fn params_are_read_without_definitions() {
    let (data, diagnostics) = read(None, br#"{"a":1}"#, &DataLimits::default());
    assert_eq!(diagnostics, json!([]));
    let data = data.unwrap();
    assert!(data.definitions().is_none());
    assert_eq!(data.params(), &json!({"a": 1}));
}

#[test]
fn params_that_hold_nothing_are_an_empty_object() {
    for params in ["", "\n", "# a comment\n", "null", "~", "{}"] {
        let (data, diagnostics) = read(None, params.as_bytes(), &DataLimits::default());
        assert_eq!(diagnostics, json!([]), "{params:?}");
        assert_eq!(data.unwrap().params(), &json!({}), "{params:?}");
    }
}

/// Editors on Windows write a byte order mark before the text.
#[test]
fn a_byte_order_mark_is_not_part_of_the_documents() {
    let (data, diagnostics) = read(
        Some("\u{feff}type: object\n".as_bytes()),
        "\u{feff}{\"a\":1}".as_bytes(),
        &DataLimits::default(),
    );
    assert_eq!(diagnostics, json!([]));
    assert_eq!(data.unwrap().params(), &json!({"a": 1}));
}
