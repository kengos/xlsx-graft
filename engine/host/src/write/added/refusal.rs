//! What an error of the rows writer is as a [`Stop`], for the `rows` and
//! `cell` ops of a sheet the session added: the refusals the sheet reports,
//! and the engine's failure for any other error.

use super::super::op_run::Run;
use super::super::stop::{Extra, Stop};
use super::rows_fault;
use crate::rows::RowsReadError;
use xlsx_graft_cell::CellError;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::WriteError;

/// What a row of a `rows` op fails to be pushed with: the error of the sheet's
/// writer, or the `Stop` of the sheet that cannot be given a row.
pub(super) enum Pushed {
    /// The writer refused the row.
    Write(WriteError),
    /// The session ends: the sheet is the first past the most sheets a session
    /// writes rows to (`sheets_with_rows_too_many`), or the writer of its rows
    /// cannot be opened.
    Stop(Stop),
}

/// The `Stop` for what ended the reading of the `rows` op `run`: a fault of its
/// JSON, or the failure to push a row.
pub(super) fn rows_stop(error: RowsReadError<Pushed>, run: &Run<'_>) -> Stop {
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

/// The `Stop` for the error `error` of pushing the row `index` of the `rows`
/// op, which gave its `row` when `row_given`.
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

/// The `Stop` for the op `run` that would take what the sheets of the session
/// hold in all past `max`: the refusal `reason`, at `pointer` of the op.
pub(in super::super) fn too_many(
    run: &Run<'_>,
    pointer: &str,
    reason: OpRefusal,
    max: usize,
) -> Stop {
    let extra = Extra {
        max: u64::try_from(max).ok(),
        ..Extra::default()
    };
    Stop::refused_with(run.line, run.op, pointer, reason, "", extra)
}

/// The `Stop` for the error `error` of writing the cell of a `cell` op.
pub(super) fn cell_stop(error: WriteError, run: &Run<'_>) -> Stop {
    match error {
        WriteError::CellRefused {
            source: CellError::DateOutOfRange,
            ..
        } => Stop::refused(run.line, run.op, "", OpRefusal::DateOutOfRange, ""),
        other => Stop::from(other),
    }
}
