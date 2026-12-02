//! [`RowsBatch`]: one batch of rows read from JSON, as the `Row` values
//! xlsx-graft-write's `RowsWriter` takes. The shape, the column types, the
//! tags and the errors are in `docs/rows-json.md`, and the JSON Schema is
//! `docs/rows-json.schema.json`.
//!
//! The object has `columns` (optional: the type and cell format of columns
//! 1, 2, …) and `rows` (each `{"row": N, "height": H, "cells": [...]}`, with
//! `row` and `height` optional, a cell being a JSON value read by its
//! column's type, a tagged object, or `null` for a cell that is not
//! written).

pub(crate) mod cell;
pub(crate) mod column;
mod error;
pub(crate) mod raw;
mod row;
#[cfg(test)]
mod tests;

use serde_json::Value;
use xlsx_graft_cell::CellRef;
use xlsx_graft_write::{Row, RowCell};

use cell::decode as decode_cell;
pub use column::ColumnType;
use column::decode_columns;
pub use error::{JsonAt, JsonKind, RowsJsonError, RowsJsonReason};
use raw::{RawColumn, RawRow};
use row::{check_keys, read_head};

/// The most cells a row has, and the most columns that are declared.
const MAX_CELLS: usize = CellRef::MAX_COLUMN as usize;

/// What a `style` name is: the number of the cell format it names, or
/// `None` for a name that was not declared.
type Styles<'s> = &'s dyn Fn(&str) -> Option<u32>;

/// One batch of rows, read from JSON and checked whole. Its text is not
/// copied: a string cell borrows the string of the `Value` it was read from.
///
/// ```
/// use serde_json::json;
/// use xlsx_graft_host::rows::RowsBatch;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let value = json!({"rows": [{"row": 2, "cells": ["a", null, 3]}]});
/// let batch = RowsBatch::decode(&value, &|_| None)?;
/// let rows: Vec<_> = batch.rows().collect();
/// assert_eq!((rows[0].number, rows[0].cells.len()), (2, 2));
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct RowsBatch<'a> {
    /// The cells of every row, in row order.
    cells: Vec<RowCell<'a>>,
    /// Each row's number, the position in `cells` where its cells end and its
    /// height.
    rows: Vec<(u32, usize, Option<f64>)>,
}

impl<'a> RowsBatch<'a> {
    /// Reads `value`, the object `{"columns": [...], "rows": [...]}`, and
    /// checks all of it. `styles` gives the number of the cell format a
    /// `style` name stands for, or `None` for a name that was not declared.
    ///
    /// Nothing is returned when anything is wrong, so a caller that pushes
    /// the rows to a `RowsWriter` only after `decode` succeeds has pushed no
    /// row of the batch when this function fails. The `RowsWriter` checks
    /// what this function does not: that a row is after the row before it,
    /// that a column is in 1 to 16,384 and after the column before it, that a
    /// number is finite (a NaN is made only when `as_f64` returns no number)
    /// and that a date, a date-time or an elapsed time is in the range of a
    /// serial date-time: from the first day of the date system to
    /// 9999-12-31T23:59:59.999.
    ///
    /// # Errors
    ///
    /// A [`RowsJsonError`] at the first fault found, in this fixed order,
    /// not the order of the document: the keys of the batch (an object's keys
    /// are taken in the order of `serde_json::Map`: dictionary order unless
    /// `serde_json`'s `preserve_order` is enabled), then `columns`, then `rows`; each
    /// array from its first element; in a row, the keys, then `row`, then
    /// `height`, then `cells`, then each cell; in a tagged cell, `style`, then the number
    /// of tags, then the tag.
    pub fn decode(
        value: &'a Value,
        styles: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Self, RowsJsonError> {
        Self::decode_after(value, styles, 0)
    }

    /// As [`decode`](Self::decode) for a batch that follows rows up to row
    /// `last_row` (0 when there are none). A row that leaves out `row` is the
    /// row after the row before it, and the first row of the batch is the row
    /// after `last_row`: so a caller that writes a sheet in several batches
    /// passes the last row it wrote, and a row of a batch is the row after
    /// the last one wherever the batch starts. A row after row 1,048,576 is a
    /// [`RowsJsonReason::RowNumber`] at that row.
    ///
    /// # Errors
    ///
    /// As [`decode`](Self::decode).
    pub fn decode_after(
        value: &'a Value,
        styles: &dyn Fn(&str) -> Option<u32>,
        last_row: u32,
    ) -> Result<Self, RowsJsonError> {
        let object = value
            .as_object()
            .ok_or_else(|| at(JsonAt::Root, RowsJsonReason::NotObject))?;
        check_keys(object, &["columns", "rows"]).map_err(|reason| at(JsonAt::Root, reason))?;
        let columns = match object.get("columns") {
            None => Vec::new(),
            Some(Value::Array(array)) => {
                let raw: Vec<RawColumn<'_>> = array.iter().map(RawColumn::of).collect();
                decode_columns(&raw, styles)?
            }
            Some(_) => return Err(at(JsonAt::Root, RowsJsonReason::NotArray)),
        };
        let rows = match object.get("rows") {
            None => return Err(at(JsonAt::Root, RowsJsonReason::MissingKey("rows"))),
            Some(Value::Array(array)) => array,
            Some(_) => return Err(at(JsonAt::Root, RowsJsonReason::NotArray)),
        };
        let mut batch = Self {
            cells: Vec::new(),
            rows: Vec::with_capacity(rows.len()),
        };
        for (index, row) in rows.iter().enumerate() {
            let previous = batch.rows.last().map_or(last_row, |&(number, ..)| number);
            batch.push_row(index, row, previous, &columns, styles)?;
        }
        Ok(batch)
    }

    /// The rows of the batch, in the order of the JSON, as `RowsWriter::push`
    /// takes them.
    pub fn rows(&self) -> impl Iterator<Item = Row<'_>> {
        let starts = std::iter::once(0).chain(self.rows.iter().map(|&(_, end, _)| end));
        self.rows
            .iter()
            .zip(starts)
            .map(|(&(number, end, height), start)| {
                let mut row = Row::new(number, self.cells.get(start..end).unwrap_or_default());
                row.height = height;
                row
            })
    }

    /// Reads the element `index` of `rows`, which follows the row `previous`,
    /// and adds it to the batch.
    fn push_row(
        &mut self,
        index: usize,
        row: &'a Value,
        previous: u32,
        columns: &[column::Column],
        styles: Styles<'_>,
    ) -> Result<(), RowsJsonError> {
        let raw = RawRow::of(row);
        let head = read_head(raw.as_ref(), index, previous)?;
        let (number, height) = (head.number, head.height);
        // `cells` is checked by `read_head` to have at most 16,384 elements, so the
        // column numbers `1_u16..` that are zipped with it never pass 16,384
        // and never overflow a `u16`.
        for ((cell_index, value), column) in head.cells.iter().enumerate().zip(1_u16..) {
            let found = decode_cell(value, columns.get(cell_index), styles).map_err(|reason| {
                let cell = JsonAt::Cell {
                    row_index: index,
                    cell_index,
                    row: number,
                };
                at(cell, reason)
            })?;
            if let Some((style, value)) = found {
                self.cells.push(RowCell::new(column, style, value));
            }
        }
        self.rows.push((number, self.cells.len(), height));
        Ok(())
    }
}

fn at(place: JsonAt, reason: RowsJsonReason) -> RowsJsonError {
    RowsJsonError { at: place, reason }
}
