//! A fault of the JSON of rows or of a cell as an `op_invalid`: the reason, the
//! place in the op and the hint of each.

use super::{of, of_cell, row_pointer};
use crate::rows::{ColumnType, JsonAt, JsonKind, RowsJsonError, RowsJsonReason};
use serde_json::{Value, json};
use xlsx_graft_cell::ValueError;
use xlsx_graft_diagnostics::OpReason;

fn root() -> JsonAt {
    JsonAt::Root
}

fn column(index: usize) -> JsonAt {
    JsonAt::Column { index }
}

fn row(index: usize) -> JsonAt {
    JsonAt::Row { index }
}

fn cell(row_index: usize, cell_index: usize) -> JsonAt {
    JsonAt::Cell {
        row_index,
        cell_index,
        row: 1,
    }
}

/// The reason, the pointer and the hint of the fault `reason` at `at` of `batch`.
fn seen(batch: &Value, at: JsonAt, reason: RowsJsonReason) -> (OpReason, String, String) {
    let fault = of(&RowsJsonError { at, reason }, batch);
    (fault.reason, fault.pointer.unwrap(), fault.hint)
}

fn is(reason: OpReason, pointer: &str, hint: &str) -> (OpReason, String, String) {
    (reason, pointer.to_owned(), hint.to_owned())
}

fn unknown(key: &str) -> RowsJsonReason {
    RowsJsonReason::UnknownKey(key.to_owned())
}

#[test]
fn a_fault_of_the_batch_is_at_the_op_or_at_its_key() {
    let batch = json!({"rows": []});
    let cases = [
        (
            root(),
            RowsJsonReason::NotObject,
            is(OpReason::NotObject, "", ""),
        ),
        (
            root(),
            RowsJsonReason::MissingKey("rows"),
            is(OpReason::Required, "", "rows"),
        ),
        (
            root(),
            unknown("rows_x"),
            is(OpReason::UnknownKey, "/rows_x", ""),
        ),
        (
            root(),
            unknown("a/b"),
            is(OpReason::UnknownKey, "/a~1b", ""),
        ),
        (
            root(),
            RowsJsonReason::NotArray,
            is(OpReason::WrongType, "/rows", "an array"),
        ),
    ];
    for (at, reason, expected) in cases {
        assert_eq!(seen(&batch, at, reason.clone()), expected, "{reason:?}");
    }
    let columns = json!({"columns": {}, "rows": []});
    assert_eq!(
        seen(&columns, root(), RowsJsonReason::NotArray),
        is(OpReason::WrongType, "/columns", "an array")
    );
    let rows = json!({"columns": [], "rows": 1});
    assert_eq!(
        seen(&rows, root(), RowsJsonReason::NotArray),
        is(OpReason::WrongType, "/rows", "an array")
    );
}

#[test]
fn a_fault_of_a_column_is_at_the_column_or_at_its_key() {
    let batch = json!({"columns": [{}, {"type": 1}], "rows": []});
    let cases = [
        (
            column(16_384),
            RowsJsonReason::TooManyCells,
            is(OpReason::OutOfRange, "/columns", "16384"),
        ),
        (
            column(1),
            RowsJsonReason::NotObject,
            is(OpReason::NotObject, "/columns/1", ""),
        ),
        (
            column(1),
            unknown("style_x"),
            is(OpReason::UnknownKey, "/columns/1/style_x", ""),
        ),
        (
            column(1),
            RowsJsonReason::ColumnType(String::from("nope")),
            is(OpReason::UnknownValue, "/columns/1/type", ""),
        ),
        (
            column(1),
            RowsJsonReason::StyleName(String::from("Nope")),
            is(OpReason::StyleUndeclared, "/columns/1/style", ""),
        ),
        (
            column(1),
            RowsJsonReason::Mismatch {
                expected: ColumnType::String,
                found: JsonKind::Number,
            },
            is(OpReason::WrongType, "/columns/1", "string"),
        ),
    ];
    for (at, reason, expected) in cases {
        assert_eq!(seen(&batch, at, reason.clone()), expected, "{reason:?}");
    }
}

#[test]
fn a_fault_of_a_row_is_at_the_row_or_at_its_key() {
    let batch = json!({"rows": [{"row": 1, "cells": []}, {"cells": []}]});
    let cases = [
        (
            row(1),
            RowsJsonReason::MissingKey("cells"),
            is(OpReason::Required, "/rows/1", "cells"),
        ),
        (
            row(1),
            unknown("heigh_t"),
            is(OpReason::UnknownKey, "/rows/1/heigh_t", ""),
        ),
        (
            row(0),
            RowsJsonReason::RowNumber,
            is(OpReason::OutOfRange, "/rows/0/row", "1 to 1048576"),
        ),
        (
            row(1),
            RowsJsonReason::RowNumber,
            is(OpReason::OutOfRange, "/rows/1", "1 to 1048576"),
        ),
        (
            row(1),
            RowsJsonReason::RowHeight,
            is(OpReason::OutOfRange, "/rows/1/height", "0 to 409"),
        ),
        (
            row(1),
            RowsJsonReason::NotArray,
            is(OpReason::WrongType, "/rows/1/cells", "an array"),
        ),
        (
            row(1),
            RowsJsonReason::TooManyCells,
            is(OpReason::OutOfRange, "/rows/1/cells", "16384"),
        ),
        (
            row(1),
            RowsJsonReason::NotObject,
            is(OpReason::NotObject, "/rows/1", ""),
        ),
    ];
    for (at, reason, expected) in cases {
        assert_eq!(seen(&batch, at, reason.clone()), expected, "{reason:?}");
    }
    assert_eq!(row_pointer(&batch, 0), "/rows/0/row");
    assert_eq!(row_pointer(&batch, 1), "/rows/1");
    assert_eq!(row_pointer(&batch, 9), "/rows/9");
}

#[test]
fn a_fault_of_a_cell_is_at_the_cell_and_says_how_its_value_is_written() {
    let batch = json!({
        "columns": [{"type": "date"}, {"type": "time"}, {}, {"type": "datetime"}, {"type": "duration"}],
        "rows": [{"cells": ["x", "x", {"error": "x"}, "x", "x", {"date": "x"}, {"value": "x", "style": "S"}]}],
    });
    let value = || RowsJsonReason::Value(ValueError::Form);
    let cases = [
        (0, "YYYY-MM-DD"),
        (1, "hh:mm:ss"),
        (2, "#N/A"),
        (3, "YYYY-MM-DDThh:mm:ss"),
        (4, "h:mm:ss"),
        (5, "YYYY-MM-DD"),
        (6, ""),
    ];
    for (index, form) in cases {
        assert_eq!(
            seen(&batch, cell(0, index), value()),
            is(
                OpReason::ValueTextInvalid,
                &format!("/rows/0/cells/{index}"),
                form
            ),
            "{index}"
        );
    }
    let at = cell(0, 2);
    let more = [
        (
            RowsJsonReason::StyleName(String::new()),
            OpReason::StyleUndeclared,
            "",
        ),
        (RowsJsonReason::TagCount, OpReason::TagsTooMany, ""),
        (RowsJsonReason::InexactInteger, OpReason::InexactInteger, ""),
        (
            RowsJsonReason::Mismatch {
                expected: ColumnType::Number,
                found: JsonKind::String,
            },
            OpReason::WrongType,
            "number",
        ),
        (unknown("dat_e"), OpReason::UnknownKey, ""),
        (unknown("date_time"), OpReason::UnknownKey, ""),
    ];
    for (reason, expected, hint) in more {
        assert_eq!(
            seen(&batch, at, reason.clone()),
            is(expected, "/rows/0/cells/2", hint),
            "{reason:?}"
        );
    }
    // A cell that is not in the batch, in a column that is not declared, has
    // no form to name.
    assert_eq!(
        seen(&batch, cell(5, 9), value()),
        is(OpReason::ValueTextInvalid, "/rows/5/cells/9", "")
    );
}

#[test]
fn a_fault_of_a_cell_op_is_at_its_key() {
    let tagged = json!({"datetime": "x", "style": "S"});
    let plain = |reason: &RowsJsonReason| {
        let fault = of_cell(reason, &tagged);
        (fault.reason, fault.pointer.unwrap(), fault.hint)
    };
    assert_eq!(
        plain(&RowsJsonReason::Value(ValueError::Range)),
        is(OpReason::ValueTextInvalid, "", "YYYY-MM-DDThh:mm:ss")
    );
    assert_eq!(
        plain(&unknown("dat_e")),
        is(OpReason::UnknownKey, "/dat_e", "")
    );
    assert_eq!(
        plain(&RowsJsonReason::StyleName(String::from("S"))),
        is(OpReason::StyleUndeclared, "/style", "")
    );
    assert_eq!(
        plain(&RowsJsonReason::TagCount),
        is(OpReason::TagsTooMany, "", "")
    );
}
