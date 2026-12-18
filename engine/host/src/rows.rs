//! [`read_rows`]: a batch of rows read from JSON, one row at a time, as the
//! `Row` values xlsx-graft-write's `RowsWriter` takes. The shape, the column
//! types and the tags are in `engine/reference/pages/rows-json.md`, and the
//! JSON Schema is `engine/reference/pages/write-ops-schema.json`.
//!
//! The object has `columns` (optional: the type and cell format of columns
//! 1, 2, …) and `rows` (each `{"row": N, "height": H, "cells": [...]}`, with
//! `row` and `height` optional, a cell being a JSON value read by its
//! column's type, a tagged object, or `null` for a cell that is not
//! written).

pub(crate) mod cell;
pub(crate) mod column;
mod error;
mod formula;
pub(crate) mod raw;
mod row;
mod stream;
#[cfg(test)]
pub(crate) mod tests;

use std::num::NonZeroU32;
use xlsx_graft_cell::CellRef;
use xlsx_graft_write::Row;

pub use column::ColumnType;
pub(crate) use stream::read as read_with;

pub use error::{JsonAt, JsonKind, RowsJsonError, RowsJsonReason, RowsReadError, ValueForm};

/// The most cells a row has, and the most columns that are declared.
const MAX_CELLS: usize = CellRef::MAX_COLUMN as usize;

/// What the caller of [`read_rows`] gives for what a batch of rows refers to
/// and writes.
pub struct Lookups<'a> {
    /// The number of the cell format a `style` name stands for, or `None`
    /// for a name that was not declared.
    pub style: &'a dyn Fn(&str) -> Option<u32>,
    /// The `cm` of the cell of a dynamic array formula, counted from 1
    /// (`xlsx_graft_write::metadata::DynamicArray::number`). It is called
    /// only when a formula that spills is read, so a caller may open the
    /// metadata then.
    pub dynamic_array: &'a dyn Fn() -> NonZeroU32,
    /// Whether the `result` of a formula is written. When it is not, the
    /// `result` is checked as a value and dropped: the formula has no cached
    /// value.
    pub formula_results: bool,
}

/// Reads the batch of rows `json`, the object `{"columns": [...], "rows":
/// [...]}`, and calls `push` with each row as soon as it is read and checked,
/// in the order of the JSON, so that what the reading holds does not grow
/// with the number of rows: at most the row being read, which has at most
/// 16,384 cells, and the `columns`. `lookups` gives the number of the cell
/// format a `style` name stands for, or `None` for a name that was not
/// declared. A row that leaves out `row` is the row after the row before it,
/// and the first row of the batch is the row after `last_row` (0 when the
/// rows follow none): so a caller that writes a sheet in several batches
/// passes the last row it wrote. A row after row 1,048,576 is a
/// [`RowsJsonReason::RowAfterLast`] at that row.
///
/// A key that the object or a row writes twice has the value written last
/// (the earlier values are read for the syntax of the JSON and not used).
///
/// The rows before a fault have been pushed when it is found, so a caller that
/// pushes them to a `RowsWriter` has pushed the rows before it when this
/// function fails, and keeps what that gives (a session that fails writes no
/// workbook). `push` is not called for the row that has the fault, nor for the
/// rows after it. The `RowsWriter` checks what this function does not: that a
/// row is after the row before it, that a column is in 1 to 16,384 and after
/// the column before it, that a number is finite and that a date, a date-time
/// or an elapsed time is in the range of a serial date-time: from the first
/// day of the date system to 9999-12-31T23:59:59.999.
///
/// ```
/// use xlsx_graft_host::rows::{Lookups, read_rows};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let json = br#"{"rows": [{"row": 2, "cells": ["a", null, 3]}]}"#;
/// let mut seen = Vec::new();
/// let lookups = Lookups {
///     style: &|_| None,
///     dynamic_array: &|| std::num::NonZeroU32::MIN,
///     formula_results: true,
/// };
/// read_rows(json, &lookups, 0, &mut |row| {
///     seen.push((row.number, row.cells.len()));
///     Ok::<(), std::convert::Infallible>(())
/// })?;
/// assert_eq!(seen, [(2, 2)]);
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// [`RowsReadError::Json`] with a [`RowsJsonError`] at the first fault found,
/// in this order: the keys of the object (the keys it has that it does not
/// take, the first in byte order of the key names), then `columns` (the type
/// of `columns`, then the number of its elements, then each column from the
/// first, and in a column its keys, then `type`, then `style`), then whether
/// `rows` is there and an array, then each row from the first, in the order
/// the JSON writes them: in a row the keys, then `row`, then `height`, then
/// `cells`, then each cell; in a tagged cell, `style`, then the number of tags,
/// then the tag. The error of `push` for a row is [`RowsReadError::Push`], at
/// that row, found in the same order, so the error `push` returns for a row is
/// found before the fault of a row after it. Bytes that are not JSON are a
/// fault, [`RowsJsonReason::NotJson`], before any row is pushed.
pub fn read_rows<E>(
    json: &[u8],
    lookups: &Lookups<'_>,
    last_row: u32,
    push: &mut dyn FnMut(&Row<'_>) -> Result<(), E>,
) -> Result<(), RowsReadError<E>> {
    stream::read(json, &[], lookups, last_row, push)
}

fn at(place: JsonAt, reason: RowsJsonReason) -> RowsJsonError {
    RowsJsonError { at: place, reason }
}
