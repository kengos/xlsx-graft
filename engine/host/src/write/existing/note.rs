//! The `note` op of an [`ExistingSheet`]: the notes the sheet has are read at the
//! first of them, a cell with a threaded comment is refused, and the note is held
//! until the session saves. Nothing of the rows is changed, so the op is taken
//! before and after every op that writes them.

use super::ExistingSheet;
use crate::write::content_op::NoteOp;
use crate::write::notes::HeldNotes;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_package::Package;
use xlsx_graft_write::notes::{NotesError, SheetNotes};

/// The notes of a worksheet the workbook had that the session adds to.
#[derive(Default)]
pub(super) struct NotedSheet {
    /// Those the ops gave.
    pub(super) held: HeldNotes,
    /// Those the sheet has, once an op needed them.
    pub(super) had: Option<SheetNotes>,
}

impl ExistingSheet<'_> {
    /// Reads the notes the sheet has from `package`, for the op `run`, when no op
    /// did before.
    ///
    /// # Errors
    ///
    /// `notes_unsupported` at `/sheet` when a note cannot be added to them, with
    /// the part that says so as the hint; `Stop::Failed` when `package` cannot be
    /// read.
    pub(in super::super) fn read_notes<R: Read + Seek>(
        &mut self,
        run: &Run<'_>,
        package: &mut Package<R>,
    ) -> Result<(), Stop> {
        if self.notes.had.is_none() {
            let had = self.edit.notes(package);
            self.notes.had = Some(had.map_err(|error| stop(run, error))?);
        }
        Ok(())
    }

    /// Holds `note`, in place of the one an earlier op gave its cell. `totals`
    /// counts the notes of the session's sheets and the bytes they take.
    ///
    /// # Errors
    ///
    /// `note_threaded` at `/at` for a cell with a threaded comment; then the
    /// refusals of [`HeldNotes::hold`].
    pub(super) fn note(
        &mut self,
        run: &Run<'_>,
        note: NoteOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let had = self.notes.had.as_ref();
        if had.is_some_and(|had| had.is_threaded(note.at)) {
            let reason = OpRefusal::NoteThreaded;
            return Err(Stop::refused(run.line, run.op, "/at", reason, ""));
        }
        self.notes.held.hold(run, note, totals)
    }
}

/// What `error`, found for the op `run`, stops the session with.
fn stop(run: &Run<'_>, error: NotesError) -> Stop {
    match error {
        NotesError::Unsupported { part } => {
            let reason = OpRefusal::NotesUnsupported;
            Stop::refused(run.line, run.op, "/sheet", reason, part.as_str())
        }
        NotesError::Write(error) => Stop::from(error),
    }
}

#[cfg(test)]
mod tests;
