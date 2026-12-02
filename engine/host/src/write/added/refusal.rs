//! What an error of the rows writer is as a [`Stop`], for the `rows` and
//! `cell` ops of a sheet the session added: the refusals the sheet reports,
//! and the engine's failure for any other error.

use super::super::stop::{Extra, Stop};
use super::Run;
use super::rows_fault;
use serde_json::Value;
use xlsx_graft_cell::CellError;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::WriteError;

/// The `Stop` for the error `error` of pushing the row `index` of the `rows`
/// op `json`.
pub(super) fn push_stop(error: WriteError, run: &Run<'_>, json: &Value, index: usize) -> Stop {
    let (line, op) = (run.line, run.op);
    match error {
        WriteError::RowOutOfOrder { row, last } => {
            let extra = Extra {
                row: Some(u64::from(row)),
                last_row: Some(u64::from(last)),
                ..Extra::default()
            };
            let pointer = rows_fault::row_pointer(json, index);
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
pub(super) fn too_many(run: &Run<'_>, pointer: &str, reason: OpRefusal, max: usize) -> Stop {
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
