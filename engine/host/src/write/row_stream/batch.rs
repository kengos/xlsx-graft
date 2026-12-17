//! [`batch`]: reads the rows of a `rows`, `appendRows` or `replaceRows` op and
//! pushes them to the sheet's [`Stream`], and what an error of reading or
//! pushing a row is as a [`Stop`]: the refusals the sheet reports, and the
//! engine's failure for any other error.

use super::Stream;
use crate::rows::{Lookups, RowsReadError, read_with};
use crate::write::op_run::{Cut, Run};
use crate::write::rows_fault;
use crate::write::stop::{Extra, Stop};
use xlsx_graft_cell::{CellError, CellRef, CellValue};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::{Row, RowsWriter, WriteError};

/// The keys of a `rows`, `appendRows` or `replaceRows` op outside its `rows` and `columns`.
pub(in crate::write) const ROWS_KEYS: &[&str] = &["op", "sheet"];

/// Writes the rows of the batch the line `line` holds, a row without a `row`
/// following the last row given. `lookups` gives the cell format of a style
/// name. The line is read one row at a time, and each row is pushed to the
/// writer in `stream` as it is read, so the rows before the one that has a
/// fault are written when the fault is found.
///
/// `after` is the row the first row must be after when `stream` holds no
/// writer: the last row of the sheet for `appendRows`, and 0 for a sheet the
/// session added and for `replaceRows`.
///
/// When `stream` holds no writer, the first row makes one with `open`, so a
/// batch with no row makes none. `open` returns a `Stop` when the sheet may
/// not be given a writer: the caller counts the sheets of the session that are
/// written rows there.
///
/// # Errors
///
/// `op_invalid` for what the batch holds that is not valid;
/// `row_out_of_order` and `date_out_of_range` for what the sheet refuses; the
/// `Stop` of `open` for the first row.
pub(in super::super) fn batch<'s>(
    line: &[u8],
    lookups: &Lookups<'_>,
    stream: &mut Option<Stream<'s>>,
    after: u32,
    open: &mut dyn FnMut(&Run<'_>) -> Result<RowsWriter<'s>, Stop>,
    run: &mut Run<'_>,
) -> Result<(), Stop> {
    let last = stream.as_ref().map_or(after, Stream::last_row);
    let mut index = 0;
    let mut push = |row: &Row<'_>| -> Result<(), Pushed> {
        let stream = Stream::opened(stream, after, || open(run)).map_err(Pushed::Stop)?;
        stream.push(row).map_err(Pushed::Write)?;
        let formula =
            |cell: &xlsx_graft_write::RowCell<'_>| matches!(cell.value, CellValue::Formula { .. });
        run.formulas |= row.cells.iter().any(formula);
        let cuts = stream.cut().iter().filter_map(|&column| {
            let place = CellRef::new(column, row.number)?;
            let pointer = format!("/rows/{index}/cells/{}", column.saturating_sub(1));
            Some(Cut { pointer, place })
        });
        run.cuts.extend(cuts);
        index += 1;
        Ok(())
    };
    read_with(line, ROWS_KEYS, lookups, last, &mut push).map_err(|error| rows_stop(error, run))
}

/// What a row of a `rows`, `appendRows` or `replaceRows` op fails to be pushed
/// with: the error of the sheet's writer, or the `Stop` of the sheet that
/// cannot be given a row.
enum Pushed {
    /// The writer refused the row.
    Write(WriteError),
    /// The session ends: the sheet is the first past the most sheets a session
    /// writes rows to (`sheets_with_rows_too_many`), or the writer of its rows
    /// cannot be opened.
    Stop(Stop),
}

/// The `Stop` for what ended the reading of the `rows`, `appendRows` or
/// `replaceRows` op `run`: a fault of its JSON, or the failure to push a row.
fn rows_stop(error: RowsReadError<Pushed>, run: &Run<'_>) -> Stop {
    match error {
        RowsReadError::Json(error) => Stop::in_op(run.line, run.op, rows_fault::of(&error)),
        RowsReadError::Push {
            error: Pushed::Stop(stop),
            ..
        } => stop,
        RowsReadError::Push {
            index,
            row_given,
            error: Pushed::Write(error),
        } => push_stop(error, run, index, row_given),
    }
}

/// The `Stop` for the error `error` of pushing the row `index` of the `rows`,
/// `appendRows` or `replaceRows` op, which gave its `row` when `row_given`.
fn push_stop(error: WriteError, run: &Run<'_>, index: usize, row_given: bool) -> Stop {
    let (line, op) = (run.line, run.op);
    match error {
        WriteError::RowOutOfOrder { row, last } => {
            let extra = Extra {
                row: Some(u64::from(row)),
                last_row: Some(u64::from(last)),
                ..Extra::default()
            };
            let pointer = rows_fault::row_pointer(index, row_given);
            Stop::refused_with(line, op, &pointer, OpRefusal::RowOutOfOrder, "", extra)
        }
        WriteError::CellRefused {
            at,
            source: CellError::DateOutOfRange,
        } => {
            let pointer = format!("/rows/{index}/cells/{}", at.column().saturating_sub(1));
            Stop::refused(line, op, &pointer, OpRefusal::DateOutOfRange, "")
        }
        other => Stop::from(other),
    }
}

#[cfg(test)]
mod tests;
