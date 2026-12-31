//! The `rows`, `cell` and `addTable` ops of an [`AddedSheet`]: the rows and
//! cells pushed to the sheet's writer, which is opened by the first of them,
//! and what an error of writing a cell is as a [`Stop`].
//!
//! - `rows` writes the `rows` of a batch, and may give the `columns` that
//!   say the type and cell format of columns 1, 2, …; the shape, the types
//!   and the tags are in `engine/reference/pages/rows-json.md`. A row that
//!   leaves out its `row` is the row after the row before it, and the first
//!   row of a `rows` op is the row after the last row the sheet was given. A
//!   row is written when it is given, so the rows must come from the top of
//!   the sheet to the bottom:
//!   a row that is not after the last one is `row_out_of_order`, with its
//!   `row` and `lastRow`. The line is read one row at a time, each row pushed
//!   to the sheet as it is read, so the faults of a `rows` op come in the order
//!   of the document: the keys of the op, its `columns`, whether `rows` is there
//!   and an array, then each row from the first (a refusal of row 2,
//!   `row_out_of_order`, comes before a fault of row 3). The rows before the
//!   one with the fault are pushed to the sheet when it is found; the session
//!   fails and writes no workbook.
//! - `cell` writes the cell `at` (`B3`) with the value and the `style` a
//!   tagged cell of a row gives (`{"op":"cell","sheet":"S","at":"B3",
//!   "number":5,"style":"Head"}`), at once: the sheet holds none of the cells
//!   of the row. A cell with no value and no `style` (`{"value":null}`) is
//!   `required`, with the hint `value`. It must be after what the sheet
//!   holds: in a row after the last row given, or, in the row a `cell` op
//!   opened, in a column after the last cell's; any other cell is
//!   `cell_behind_rows` with the `lastRow` and, in the open row, the
//!   `lastColumn`. The open row is the row that `cell` ops are adding cells
//!   to, and it has no height. A `rows` op closes the open row, and its first
//!   row follows it.
//! - `addTable` writes the names of its columns to the header cells, as a
//!   `cell` op for each from `at` to the right would, so the op is sent before
//!   the rows of the table. The table is held until the session saves
//!   (`tables.rs`).
//!
//! The memory a sheet takes does not grow with the number of its rows or of its
//! cells: a sheet that was given a row holds, until the session saves, the
//! state of one compressor (about 0.45 MiB with its buffers) and the bytes of
//! the row or the cell being written, which are at most 64 KiB once the row is
//! written. A workbook written to a file (`write_path`) keeps the compressed
//! rows of each sheet in a temporary file, open from the first byte; one
//! written to memory (`write_bytes`) keeps up to
//! [`part_spill_bytes`](xlsx_graft_write::WriteLimits::part_spill_bytes) of
//! them for each sheet in memory before the host's scratch storage takes them.
//! So the sheets of a session that were given a row are at most 8, the sheets a
//! session deleted not counted: a `rows`, `cell` or `addTable` op that gives a
//! row to a ninth sheet is `sheets_with_rows_too_many`, with `max` 8 and the
//! pointer `/sheet`. A `rows` op with no row writes no row, so the sheet it
//! names is not counted. Once the limit is reached, a sheet that holds rows is
//! still given more rows, and every sheet, with rows or not, is still given
//! `merge`, `columnWidth`, `freezePanes`, `autoFilter` and `protectSheet`, and
//! a sheet that holds rows `addTable`.

use super::AddedSheet;
use crate::rows::Lookups;
use crate::rows::cell::decode;
use crate::rows::raw::RawCell;
use crate::write::content_op::AddTable;
use crate::write::fields::OpFault;
use crate::write::op_run::{Cut, Run};
use crate::write::row_stream::{self, Start, Stream};
use crate::write::rows_fault;
use crate::write::stop::{Extra, Stop};
use crate::write::totals::Totals;
use serde_json::Value;
use xlsx_graft_cell::{CellError, CellRef, CellValue, Written};
use xlsx_graft_diagnostics::{OpReason, OpRefusal};
use xlsx_graft_write::{RowCell, WriteError};

impl<'s> AddedSheet<'s> {
    /// The writer of the rows, opened when it is first needed.
    ///
    /// # Errors
    ///
    /// `sheets_with_rows_too_many` when the writer is to be opened and the
    /// session writes rows to the most sheets already.
    fn stream(&mut self, run: &Run<'_>, totals: &mut Totals) -> Result<&mut Stream<'s>, Stop> {
        let maker = &self.maker;
        Stream::opened(&mut self.stream, Start::after(0), || {
            totals.open_rows_sheet(run)?;
            Ok(maker.writer())
        })
    }

    /// Writes the rows of the batch the line `line` holds, a row without a
    /// `row` following the last row given. `lookups` gives the cell format of a
    /// style name. The line is read one row at a time, and each row is pushed
    /// to the sheet's writer as it is read, so the rows before the one that
    /// has a fault are written when the fault is found.
    ///
    /// # Errors
    ///
    /// `op_invalid` for what the batch holds that is not valid;
    /// `row_out_of_order` and `date_out_of_range` for what the sheet refuses;
    /// `sheets_with_rows_too_many` for the sheet that is the first past the
    /// most the session writes rows to (`totals` counts them), when its first
    /// row is read.
    pub(in super::super) fn rows(
        &mut self,
        run: &mut Run<'_>,
        line: &[u8],
        lookups: &Lookups<'_>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        // An op that has no row still closes the row the `cell` ops opened.
        if let Some(stream) = self.stream.as_mut() {
            stream.close().map_err(Stop::from)?;
        }
        let maker = &self.maker;
        row_stream::batch(
            line,
            lookups,
            &mut self.stream,
            Start::after(0),
            &mut |run| {
                totals.open_rows_sheet(run)?;
                Ok(maker.writer())
            },
            run,
        )
    }

    /// Writes the cell at `at` whose JSON is `tagged` (see
    /// [`CellOp`](crate::write::content_op::CellOp)), which must be after the rows and
    /// cells given. `lookups` gives the cell format of a style name.
    ///
    /// # Errors
    ///
    /// `op_invalid` for a value that is not valid, `cell_behind_rows` for a
    /// cell that is not after the last given, `date_out_of_range` for a date
    /// the date system cannot hold, `sheets_with_rows_too_many` as for
    /// [`rows`](Self::rows).
    pub(in super::super) fn cell(
        &mut self,
        run: &mut Run<'_>,
        at: CellRef,
        tagged: &Value,
        lookups: &Lookups<'_>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let invalid = |fault| Stop::in_op(run.line, run.op, rows_fault::of_cell(&fault));
        let raw = RawCell::of(tagged);
        let decoded = decode(&raw, None, at, lookups).map_err(invalid)?;
        let (style, value) = decoded.unwrap_or((None, CellValue::Empty));
        run.formulas |= matches!(value, CellValue::Formula { .. });
        if style.is_none() && value == CellValue::Empty {
            let fault = OpFault::at(OpReason::Required, "", "value");
            return Err(Stop::in_op(run.line, run.op, fault));
        }
        let stream = self.stream_at(run, at, totals)?;
        let written = stream
            .put(at.row(), &RowCell::new(at.column(), style, value))
            .map_err(|error| cell_stop(error, run))?;
        if written == Written::Truncated {
            // A formula cell is cut only in its `result`, the one string it
            // holds that is not limited to 8,192 units on its own.
            let formula = matches!(value, CellValue::Formula { .. });
            run.cuts.push(Cut {
                pointer: String::from(if formula { "/result" } else { "" }),
                place: at,
            });
        }
        Ok(())
    }

    /// The writer of the rows, for the op `run` that writes cells from `at` to
    /// the right.
    ///
    /// # Errors
    ///
    /// `sheets_with_rows_too_many` as [`stream`](Self::stream) says, and
    /// `cell_behind_rows` when `at` is not after the rows and cells given.
    fn stream_at(
        &mut self,
        run: &Run<'_>,
        at: CellRef,
        totals: &mut Totals,
    ) -> Result<&mut Stream<'s>, Stop> {
        let (row, column) = (at.row(), at.column());
        let stream = self.stream(run, totals)?;
        let last = stream.last_row();
        let open = stream.open_column();
        let behind_in_row = !open.is_some_and(|open| column > open);
        if row < last || (row == last && behind_in_row) {
            let last_column = open.filter(|_| row == last);
            let extra = Extra {
                last_row: Some(u64::from(last)),
                last_column: last_column.map(u64::from),
                ..Extra::default()
            };
            let reason = OpRefusal::CellBehindRows;
            return Err(Stop::refused_with(
                run.line, run.op, "/at", reason, "", extra,
            ));
        }
        Ok(stream)
    }

    /// Writes the header of `table` and holds the table, for the op `run`.
    /// `totals` counts the tables the session adds in all, and their columns.
    ///
    /// # Errors
    ///
    /// `tables_too_many` and `table_columns_too_many` when the session would
    /// add more than the most; `cell_behind_rows` for a header that is not
    /// after the rows and cells given, and `sheets_with_rows_too_many` as for
    /// [`rows`](Self::rows).
    pub(in super::super) fn add_table(
        &mut self,
        run: &Run<'_>,
        table: AddTable,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.add_table(run, table.columns.len())?;
        let stream = self.stream_at(run, table.at, totals)?;
        for (cell, name) in table.header_cells() {
            let header = RowCell::new(cell.column(), None, CellValue::String(name));
            // The name of a column is shorter than the most a cell holds, so
            // no text is cut.
            let _ = stream.put(cell.row(), &header).map_err(Stop::from)?;
        }
        self.tables.hold(table, run.line);
        Ok(())
    }
}

/// The `Stop` for the error `error` of writing the cell of a `cell` op.
fn cell_stop(error: WriteError, run: &Run<'_>) -> Stop {
    match error {
        WriteError::CellRefused {
            source: CellError::DateOutOfRange,
            ..
        } => Stop::refused(run.line, run.op, "", OpRefusal::DateOutOfRange, ""),
        other => Stop::from(other),
    }
}

#[cfg(test)]
mod tests;
