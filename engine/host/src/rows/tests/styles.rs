//! The cell formats: a cell's `style` over its column's, and a name that was
//! not declared.

use super::{decoded, one_cell, only, reason, refused};
use crate::rows::{JsonAt, RowsJsonReason};
use serde_json::json;

#[test]
fn a_cells_style_is_used_over_its_columns_and_the_columns_over_none() {
    let columns = json!([{"style": "date1"}]);
    for (cell, expected) in [
        (json!("a"), Some(1)),
        (json!({"string": "a"}), Some(1)),
        (json!({"string": "a", "style": "text1"}), Some(2)),
        (json!({"style": "text1"}), Some(2)),
        (json!({"value": "a", "style": "text1"}), Some(2)),
        (json!({"style": "date1"}), Some(1)),
    ] {
        let value = one_cell(&columns, &cell);
        assert_eq!(only(&decoded(&value)).unwrap().style, expected, "{cell}");
    }
    for (columns, cell) in [
        (json!([]), json!("a")),
        (json!([{}]), json!({"string": "a"})),
        (json!([{"type": "string"}]), json!("a")),
    ] {
        let value = one_cell(&columns, &cell);
        assert_eq!(only(&decoded(&value)).unwrap().style, None);
    }
}

#[test]
fn a_style_that_is_not_declared_is_refused_where_it_is_written() {
    let value = one_cell(&json!([]), &json!({"string": "a", "style": "nope"}));
    let error = refused(&value);
    assert_eq!(error.reason, RowsJsonReason::StyleName("nope".into()));
    assert!(matches!(
        error.at,
        JsonAt::Cell {
            cell_index: 0,
            row: 1,
            ..
        }
    ));
}

#[test]
fn a_style_that_is_not_a_string_is_refused_before_the_tags_are_counted() {
    let value = one_cell(&json!([]), &json!({"style": 1, "string": "a", "number": 1}));
    assert!(matches!(reason(&value), RowsJsonReason::Mismatch { .. }));
}

#[test]
fn a_style_name_is_cut_to_64_bytes_in_the_error() {
    let long = "s".repeat(100);
    let value = one_cell(&json!([]), &json!({"style": long}));
    assert_eq!(reason(&value), RowsJsonReason::StyleName("s".repeat(64)));
}
