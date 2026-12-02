//! Tests for `RowsBatch`, driven through `decode` and `rows`: `shape` covers
//! the object, the rows and the columns and where each fault is reported,
//! `types` the column types and the tags, `styles` the cell formats,
//! `numbers` the integers and floating point numbers, `bounds` the limits
//! of a row number and of the cells of a row, `omitted` `decode_after` and
//! the rows without `row`, `height` a row's height, `messages` the text of
//! an error, and `writer` the rows written by a `RowsWriter`.

mod bounds;
mod height;
mod messages;
mod numbers;
mod omitted;
mod shape;
mod styles;
mod types;
mod writer;

use crate::rows::{RowsBatch, RowsJsonError, RowsJsonReason};
use serde_json::{Value, json};
use xlsx_graft_write::RowCell;

/// The cell formats of the tests: `date1` is 1, `text1` is 2.
pub(super) fn styles(name: &str) -> Option<u32> {
    match name {
        "date1" => Some(1),
        "text1" => Some(2),
        _ => None,
    }
}

/// A batch of the one row 1, holding `cell`, under `columns`.
pub(super) fn one_cell(columns: &Value, cell: &Value) -> Value {
    json!({"columns": columns, "rows": [{"row": 1, "cells": [cell]}]})
}

/// `value` read, which must be accepted.
pub(super) fn decoded(value: &Value) -> RowsBatch<'_> {
    RowsBatch::decode(value, &styles).unwrap()
}

/// The error `value` is refused with.
pub(super) fn refused(value: &Value) -> RowsJsonError {
    RowsBatch::decode(value, &styles).unwrap_err()
}

/// Why `value` is refused.
pub(super) fn reason(value: &Value) -> RowsJsonReason {
    refused(value).reason
}

/// The only cell of a batch, `None` when it holds no cell.
pub(super) fn only<'a>(batch: &'a RowsBatch<'_>) -> Option<RowCell<'a>> {
    let mut rows = batch.rows();
    let cells = rows.next().unwrap().cells;
    assert!(rows.next().is_none());
    assert!(cells.len() <= 1);
    cells.first().copied()
}
