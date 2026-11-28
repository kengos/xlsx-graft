//! Integers and floating point numbers: which a JSON number is read as and
//! which are refused.

use super::{decoded, one_cell, only, reason};
use crate::rows::RowsJsonReason;
use serde_json::{Value, json};
use xlsx_graft_cell::CellValue;

/// A batch of one cell, the JSON `text`, in a column of the type `type_name`.
fn number(text: &str, type_name: &str) -> Value {
    let cell: Value = serde_json::from_str(text).unwrap();
    one_cell(&json!([{"type": type_name}]), &cell)
}

/// A batch of one cell, the JSON `text` under the tag `number`.
fn tagged(text: &str) -> Value {
    let cell: Value = serde_json::from_str(&format!(r#"{{"number": {text}}}"#)).unwrap();
    one_cell(&json!([]), &cell)
}

/// Every way a number can be given: in a `number` column, in an `auto`
/// column and under the `number` tag.
fn batches(text: &str) -> [Value; 3] {
    [number(text, "number"), number(text, "auto"), tagged(text)]
}

#[test]
fn an_integer_of_at_most_2_pow_53_in_absolute_value_is_an_integer() {
    for (text, expected) in [
        ("0", 0),
        ("-1", -1),
        ("9007199254740992", 9_007_199_254_740_992),
        ("-9007199254740992", -9_007_199_254_740_992),
    ] {
        for value in batches(text) {
            assert_eq!(
                only(&decoded(&value)).unwrap().value,
                CellValue::Integer(expected),
                "{text}"
            );
        }
    }
}

#[test]
fn an_integer_of_i64_or_u64_range_past_2_pow_53_in_absolute_value_is_refused() {
    for text in [
        "9007199254740993",
        "-9007199254740993",
        "1152921504606846976",
        "9223372036854775807",
        "-9223372036854775808",
        "9223372036854775808",
        "18446744073709551615",
    ] {
        for value in batches(text) {
            assert_eq!(reason(&value), RowsJsonReason::InexactInteger, "{text}");
        }
    }
}

#[test]
fn a_number_that_is_not_in_the_u64_range_or_has_a_fraction_is_a_floating_point_number() {
    for (text, expected) in [
        ("1.5", 1.5),
        ("-0.25", -0.25),
        ("1e2", 100.0),
        ("5.0", 5.0),
        ("1e20", 1e20),
        ("18446744073709551616", 18_446_744_073_709_551_616.0),
        ("-9223372036854775809", -9_223_372_036_854_775_809.0),
        ("12345678901234567890123", 1.234_567_890_123_456_8e22),
    ] {
        for value in batches(text) {
            assert_eq!(
                only(&decoded(&value)).unwrap().value,
                CellValue::Number(expected),
                "{text}"
            );
        }
    }
}
