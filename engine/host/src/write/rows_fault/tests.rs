//! A fault of the JSON of rows or of a cell as an `op_invalid`: the reason, the
//! place in the op and the hint of each.

use super::{of, of_cell, row_pointer};
use crate::rows::cell::CellFault;
use crate::rows::{ColumnType, JsonAt, JsonKind, RowsJsonError, RowsJsonReason, ValueForm};
use xlsx_graft_cell::{CellRef, ValueError};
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

fn cell(row_index: usize, cell_index: usize, form: ValueForm) -> JsonAt {
    JsonAt::Cell {
        row_index,
        cell_index,
        row: 1,
        form,
    }
}

/// The reason, the pointer and the hint of the fault `reason` at `at`.
fn seen(at: JsonAt, reason: RowsJsonReason) -> (OpReason, String, String) {
    let fault = of(&RowsJsonError { at, reason });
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
    let cases = [
        (
            root(),
            RowsJsonReason::NotObject,
            is(OpReason::NotObject, "", ""),
        ),
        (
            root(),
            RowsJsonReason::NotJson(7),
            is(OpReason::Malformed, "", "column 7"),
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
        (
            JsonAt::Columns,
            RowsJsonReason::NotArray,
            is(OpReason::WrongType, "/columns", "an array"),
        ),
    ];
    for (at, reason, expected) in cases {
        assert_eq!(seen(at, reason.clone()), expected, "{reason:?}");
    }
}

#[test]
fn a_fault_of_a_column_is_at_the_column_or_at_its_key() {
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
        assert_eq!(seen(at, reason.clone()), expected, "{reason:?}");
    }
}

#[test]
fn a_fault_of_a_row_is_at_the_row_or_at_its_key() {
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
            RowsJsonReason::RowAfterLast,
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
        assert_eq!(seen(at, reason.clone()), expected, "{reason:?}");
    }
}

#[test]
fn the_place_of_a_row_the_writer_refuses_is_its_row_key_when_it_gave_one() {
    assert_eq!(row_pointer(0, true), "/rows/0/row");
    assert_eq!(row_pointer(1, false), "/rows/1");
    assert_eq!(row_pointer(9, false), "/rows/9");
}

#[test]
fn a_fault_of_a_cell_is_at_the_cell_and_says_how_its_value_is_written() {
    let value = || RowsJsonReason::Value(ValueError::Form);
    let cases = [
        (ValueForm::Date, "YYYY-MM-DD"),
        (ValueForm::Time, "hh:mm:ss"),
        (ValueForm::Error, "#N/A"),
        (ValueForm::DateTime, "YYYY-MM-DDThh:mm:ss"),
        (ValueForm::Duration, "h:mm:ss"),
        (ValueForm::Other, ""),
    ];
    for (index, (form, hint)) in cases.into_iter().enumerate() {
        assert_eq!(
            seen(cell(0, index, form), value()),
            is(
                OpReason::ValueTextInvalid,
                &format!("/rows/0/cells/{index}"),
                hint
            ),
            "{form:?}"
        );
    }
    let at = cell(0, 2, ValueForm::Error);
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
            seen(at, reason.clone()),
            is(expected, "/rows/0/cells/2", hint),
            "{reason:?}"
        );
    }
}

#[test]
fn a_fault_of_a_cell_op_is_at_its_key() {
    let plain = |reason: RowsJsonReason, form| {
        let fault = of_cell(&CellFault {
            reason,
            form,
            key: None,
        });
        (fault.reason, fault.pointer.unwrap(), fault.hint)
    };
    let range = RowsJsonReason::Value(ValueError::Range);
    assert_eq!(
        plain(range, ValueForm::DateTime),
        is(OpReason::ValueTextInvalid, "", "YYYY-MM-DDThh:mm:ss")
    );
    assert_eq!(
        plain(unknown("dat_e"), ValueForm::Other),
        is(OpReason::UnknownKey, "/dat_e", "")
    );
    assert_eq!(
        plain(
            RowsJsonReason::StyleName(String::from("S")),
            ValueForm::Other
        ),
        is(OpReason::StyleUndeclared, "/style", "")
    );
    assert_eq!(
        plain(RowsJsonReason::TagCount, ValueForm::Other),
        is(OpReason::TagsTooMany, "", "")
    );
}

/// The reason, the pointer and the hint of a fault `reason` of the key `key`
/// of a cell.
fn at_key(reason: RowsJsonReason, key: &'static str) -> (OpReason, String, String) {
    let fault = of_cell(&CellFault {
        reason,
        form: ValueForm::Other,
        key: Some(key),
    });
    (fault.reason, fault.pointer.unwrap(), fault.hint)
}

#[test]
fn an_array_that_is_not_a_range_or_not_at_the_cell_is_at_the_key_array() {
    let cell = CellRef::new(2, 3).unwrap();
    assert_eq!(
        at_key(RowsJsonReason::ArrayRange, "array"),
        is(OpReason::NotRange, "/array", "")
    );
    assert_eq!(
        at_key(RowsJsonReason::ArrayNotAtCell(cell), "array"),
        is(OpReason::ArrayNotAtCell, "/array", "B3")
    );
}

#[test]
fn a_value_that_an_auto_column_does_not_take_names_the_type_auto_as_before() {
    let mismatch = RowsJsonReason::Mismatch {
        expected: ColumnType::Auto,
        found: JsonKind::Array,
    };
    assert_eq!(
        seen(cell(0, 1, ValueForm::Other), mismatch),
        is(OpReason::WrongType, "/rows/0/cells/1", "auto")
    );
}

#[test]
fn a_result_that_is_not_a_scalar_says_what_is_written_and_is_at_the_key_result() {
    let mismatch = RowsJsonReason::ResultType {
        found: JsonKind::Null,
    };
    assert_eq!(
        at_key(mismatch, "result"),
        is(
            OpReason::WrongType,
            "/result",
            "a number, a string or a boolean"
        )
    );
}
