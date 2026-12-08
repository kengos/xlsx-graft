//! Tests for `read_rows`, driven through `read` and `Batch::rows`: `shape` covers
//! the object, the rows and the columns and where each fault is reported,
//! `types` the column types and the tags, `formulas` the `formula` tag,
//! its `array` and its `result`, `styles` the cell formats,
//! `numbers` the integers and floating point numbers, `bounds` the limits
//! of a row number and of the cells of a row, `omitted` `last_row` and
//! the rows without `row`, `height` a row's height, `messages` the text of
//! an error, and `writer` the rows written by a `RowsWriter`.

mod bounds;
mod formulas;
mod height;
mod messages;
mod numbers;
mod omitted;
mod shape;
mod stream;
mod styles;
mod types;
mod writer;

use crate::rows::{Lookups, RowsJsonError, RowsJsonReason, RowsReadError, read_rows};
use serde_json::{Value, json};
use std::convert::Infallible;
use std::num::NonZeroU32;
use xlsx_graft_cell::{CellValue, FormulaResult};
use xlsx_graft_write::{Row, RowCell};

/// The lookups of a batch whose style names `style` resolves, whose dynamic
/// array formulas are numbered 1 and whose formula results are written.
pub(crate) fn lookups(style: &dyn Fn(&str) -> Option<u32>) -> Lookups<'_> {
    Lookups {
        style,
        dynamic_array: &|| NonZeroU32::MIN,
        formula_results: true,
    }
}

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

/// The rows a batch was read into, kept after the reading: the text of a cell
/// is leaked, which a test may do and the reading itself never does.
#[derive(Debug)]
pub(super) struct Batch {
    rows: Vec<Row<'static>>,
}

impl Batch {
    /// The rows, in the order of the JSON.
    pub(super) fn rows(&self) -> impl Iterator<Item = Row<'static>> {
        self.rows.iter().copied()
    }
}

/// `value` with the lifetime of a leaked copy of the text it borrows.
fn leaked(value: CellValue<'_>) -> CellValue<'static> {
    match value {
        CellValue::String(text) => CellValue::String(Box::leak(text.to_owned().into_boxed_str())),
        CellValue::Empty => CellValue::Empty,
        CellValue::Number(number) => CellValue::Number(number),
        CellValue::Integer(number) => CellValue::Integer(number),
        CellValue::Bool(flag) => CellValue::Bool(flag),
        CellValue::Error(error) => CellValue::Error(error),
        CellValue::Date(date) => CellValue::Date(date),
        CellValue::Time(time) => CellValue::Time(time),
        CellValue::DateTime(date_time) => CellValue::DateTime(date_time),
        CellValue::Elapsed(elapsed) => CellValue::Elapsed(elapsed),
        CellValue::Formula { text, kind, result } => CellValue::Formula {
            text: Box::leak(text.to_owned().into_boxed_str()),
            kind,
            result: result.map(leaked_result),
        },
        other => panic!("a cell read from JSON is not {other:?}"),
    }
}

/// `result` with the lifetime of a leaked copy of the text it borrows.
fn leaked_result(result: FormulaResult<'_>) -> FormulaResult<'static> {
    match result {
        FormulaResult::String(text) => {
            FormulaResult::String(Box::leak(text.to_owned().into_boxed_str()))
        }
        FormulaResult::Number(number) => FormulaResult::Number(number),
        FormulaResult::Bool(flag) => FormulaResult::Bool(flag),
        other => panic!("a result read from JSON is not {other:?}"),
    }
}

/// A copy of `row` that does not borrow what it was read from.
fn kept(row: &Row<'_>) -> Row<'static> {
    let cells: Vec<RowCell<'static>> = (row.cells.iter())
        .map(|cell| RowCell::new(cell.column, cell.style, leaked(cell.value)))
        .collect();
    let mut copy = Row::new(row.number, Box::leak(cells.into_boxed_slice()));
    copy.height = row.height;
    copy
}

/// The bytes `json` read after `last_row`, which keeps the rows it pushes.
pub(super) fn read_bytes(json: &[u8], last_row: u32) -> Result<Batch, RowsJsonError> {
    let mut rows = Vec::new();
    let outcome = read_rows(json, &lookups(&styles), last_row, &mut |row| {
        rows.push(kept(row));
        Ok::<(), Infallible>(())
    });
    match outcome {
        Ok(()) => Ok(Batch { rows }),
        Err(RowsReadError::Json(error)) => Err(error),
        Err(RowsReadError::Push { error, .. }) => match error {},
    }
}

/// `value` read after `last_row`.
pub(super) fn read(value: &Value, last_row: u32) -> Result<Batch, RowsJsonError> {
    read_bytes(value.to_string().as_bytes(), last_row)
}

/// `value` read, which must be accepted.
pub(super) fn decoded(value: &Value) -> Batch {
    read(value, 0).unwrap()
}

/// The error `value` is refused with.
pub(super) fn refused(value: &Value) -> RowsJsonError {
    read(value, 0).unwrap_err()
}

/// Why `value` is refused.
pub(super) fn reason(value: &Value) -> RowsJsonReason {
    refused(value).reason
}

/// The only cell of a batch, `None` when it holds no cell.
pub(super) fn only(batch: &Batch) -> Option<RowCell<'static>> {
    let mut rows = batch.rows();
    let cells = rows.next().unwrap().cells;
    assert!(rows.next().is_none());
    assert!(cells.len() <= 1);
    cells.first().copied()
}
