//! The text of an error, and that a name in it is cut.

use super::{one_cell, refused};
use crate::rows::{ColumnType, JsonAt, JsonKind, RowsJsonReason};
use serde_json::json;
use xlsx_graft_cell::{CellRef, ValueError};
use xlsx_graft_write::formula::FormulaError;

#[test]
fn an_error_is_displayed_as_its_position_and_its_reason() {
    for (value, expected) in [
        (json!(1), "the batch: not a JSON object"),
        (json!({}), "the batch: the key `rows` is missing"),
        (
            json!({"columns": [{"type": "x"}], "rows": []}),
            "columns[0]: \"x\" is not a column type",
        ),
        (
            json!({"rows": [{"row": 0, "cells": []}]}),
            "rows[0]: the row number is not an integer from 1 to 1048576",
        ),
        (
            json!({"rows": [{"row": 1, "height": 410, "cells": []}]}),
            "rows[0]: the row height is not a number from 0 to 409",
        ),
        (
            json!({"rows": [{"row": 3, "cells": [1, 2, {"number": "a"}]}]}),
            "rows[0].cells[2]: expected number, found string",
        ),
        (
            json!({"rows": [{"row": 3, "cells": [{"date": "2024-02-30"}]}]}),
            "rows[0].cells[0]: the text is not the value it stands for: out of the value's range",
        ),
        (
            json!({"rows": [{"row": 3, "cells": [{"a": 1, "b": 2}]}]}),
            "rows[0].cells[0]: a cell has more than one tag",
        ),
        (
            json!({"rows": [{"row": 3, "cells": [1, {"number": 9_007_199_254_740_993_i64}]}]}),
            "rows[0].cells[1]: the integer's absolute value is past 2^53",
        ),
    ] {
        assert_eq!(refused(&value).to_string(), expected);
    }
}

#[test]
fn the_remaining_reasons_and_positions_are_displayed() {
    for (reason, expected) in [
        (RowsJsonReason::NotArray, "not a JSON array"),
        (
            RowsJsonReason::UnknownKey("k".into()),
            "the key \"k\" is not allowed here",
        ),
        (
            RowsJsonReason::StyleName("s".into()),
            "the style \"s\" is not declared",
        ),
        (RowsJsonReason::TooManyCells, "more than 16384 elements"),
        (
            RowsJsonReason::RowHeight,
            "the row height is not a number from 0 to 409",
        ),
        (
            RowsJsonReason::Mismatch {
                expected: ColumnType::DateTime,
                found: JsonKind::Object,
            },
            "expected datetime, found object",
        ),
        (
            RowsJsonReason::Formula(FormulaError::LeadingEquals),
            "the formula is not valid: the formula starts with '=', which a workbook does not \
             store: write it without the '='",
        ),
        (
            RowsJsonReason::Formula(FormulaError::Empty),
            "the formula is not valid: the formula is empty or only white space",
        ),
        (
            RowsJsonReason::ResultType {
                found: JsonKind::Null,
            },
            "the result is not a number, a string or a boolean: found null",
        ),
        (
            RowsJsonReason::ArrayRange,
            "the array is not a range of cells such as A1:B2, or a cell",
        ),
        (
            RowsJsonReason::ArrayNotAtCell(CellRef::new(2, 3).unwrap()),
            "the top-left cell of the array is not B3, the cell of the formula",
        ),
        (
            RowsJsonReason::Value(ValueError::Form),
            "the text is not the value it stands for: not in the form of the value",
        ),
    ] {
        assert_eq!(reason.to_string(), expected);
    }
    assert_eq!(JsonAt::Root.to_string(), "the batch");
    assert_eq!(JsonAt::Column { index: 4 }.to_string(), "columns[4]");
    assert_eq!(JsonKind::Null.to_string(), "null");
    assert_eq!(JsonKind::Bool.to_string(), "boolean");
    assert_eq!(JsonKind::Number.to_string(), "number");
    assert_eq!(JsonKind::String.to_string(), "string");
    assert_eq!(JsonKind::Array.to_string(), "array");
}

#[test]
fn a_name_of_64_bytes_is_kept_whole_and_one_of_65_is_cut() {
    for (name, echoed) in [
        ("k".repeat(64), "k".repeat(64)),
        ("k".repeat(65), "k".repeat(64)),
    ] {
        let value = json!({"rows": [], name: 1});
        assert_eq!(refused(&value).reason, RowsJsonReason::UnknownKey(echoed));
    }
}

#[test]
fn a_name_is_cut_at_a_character_boundary_not_inside_a_character() {
    // 63 bytes, then a 3-byte character that would end at byte 66.
    let name = format!("{}あ", "k".repeat(63));
    let value = json!({"rows": [], name: 1});
    assert_eq!(
        refused(&value).reason,
        RowsJsonReason::UnknownKey("k".repeat(63))
    );
    // A name of 30 characters of 3 bytes (90 bytes) is cut to 21 characters
    // (63 bytes).
    let value = json!({"columns": [{"type": "あ".repeat(30)}], "rows": []});
    assert_eq!(
        refused(&value).reason,
        RowsJsonReason::ColumnType("あ".repeat(21))
    );
}

#[test]
fn a_tag_name_is_cut_to_64_bytes_at_a_character_boundary() {
    let ascii = "t".repeat(65);
    let value = one_cell(&json!([]), &json!({ ascii: 1 }));
    assert_eq!(
        refused(&value).reason,
        RowsJsonReason::UnknownKey("t".repeat(64))
    );
    let multibyte = format!("{}あ", "t".repeat(63));
    let value = one_cell(&json!([]), &json!({ multibyte: 1 }));
    assert_eq!(
        refused(&value).reason,
        RowsJsonReason::UnknownKey("t".repeat(63))
    );
}
