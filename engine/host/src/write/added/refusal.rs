//! What an error of the rows writer is as a [`Stop`], for the `cell` op of a
//! sheet the session added: the refusal the sheet reports, and the engine's
//! failure for any other error.

use super::super::op_run::Run;
use super::super::stop::Stop;
use xlsx_graft_cell::CellError;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::WriteError;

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
