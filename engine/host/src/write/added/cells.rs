//! The `rows` and `cell` ops of an [`AddedSheet`]: the rows and cells pushed to
//! the sheet's writer, which is opened by the first of them, and what an error
//! of writing a cell is as a [`Stop`].

use super::AddedSheet;
use crate::rows::cell::decode;
use crate::rows::raw::RawCell;
use crate::write::fields::OpFault;
use crate::write::op_run::{Cut, Run};
use crate::write::row_stream::{self, Stream};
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
        Stream::opened(&mut self.stream, || {
            totals.open_rows_sheet(run)?;
            Ok(maker.writer())
        })
    }

    /// Writes the rows of the batch the line `line` holds, a row without a
    /// `row` following the last row given. `styles` gives the cell format of a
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
        styles: &dyn Fn(&str) -> Option<u32>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        // An op that has no row still closes the row the `cell` ops opened.
        if let Some(stream) = self.stream.as_mut() {
            stream.close().map_err(Stop::from)?;
        }
        let maker = &self.maker;
        row_stream::batch(
            line,
            styles,
            &mut self.stream,
            &mut |run| {
                totals.open_rows_sheet(run)?;
                Ok(maker.writer())
            },
            run,
        )
    }

    /// Writes the cell at `at` whose JSON is `tagged` (see
    /// [`CellOp`](crate::write::content_op::CellOp)), which must be after the rows and
    /// cells given. `styles` gives the cell format of a style name.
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
        styles: &dyn Fn(&str) -> Option<u32>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let invalid = |fault| Stop::in_op(run.line, run.op, rows_fault::of_cell(&fault));
        let raw = RawCell::of(tagged);
        let decoded = decode(&raw, None, styles).map_err(invalid)?;
        let (style, value) = decoded.unwrap_or((None, CellValue::Empty));
        if style.is_none() && value == CellValue::Empty {
            let fault = OpFault::at(OpReason::Required, "", "value");
            return Err(Stop::in_op(run.line, run.op, fault));
        }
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
        let written = stream
            .put(row, &RowCell::new(column, style, value))
            .map_err(|error| cell_stop(error, run))?;
        if written == Written::Truncated {
            run.cuts.push(Cut {
                pointer: String::new(),
                place: at,
            });
        }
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
