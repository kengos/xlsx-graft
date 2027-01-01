//! The notes the `note` ops give a sheet: [`HeldNotes`] holds them, each under
//! its cell so that a later op takes the place of an earlier one, until the
//! session saves. [`accepted_note`] says which workbooks take none.

use super::content_op::NoteOp;
use super::held_size::of_note;
use super::links::Refused;
use super::op_run::Run;
use super::stop::Stop;
use super::totals::Totals;
use std::collections::BTreeMap;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::notes::Note;

/// The note `op`, or its refusal when the workbook is Strict (`strict`): the
/// frames of notes are VML, which a Strict workbook has none of.
pub(super) fn accepted_note(op: NoteOp, strict: bool) -> Result<NoteOp, Refused> {
    if strict {
        return Err(("/op", OpRefusal::NoteInStrict, ""));
    }
    Ok(op)
}

/// A note held, its cell the key of the table it is in.
struct Held {
    /// The line of its op.
    line: u64,
    note: Note,
    /// What it takes of the bytes a session holds for its texts.
    bytes: usize,
}

/// The notes the ops give a sheet, by their cells.
#[derive(Default)]
pub(super) struct HeldNotes {
    notes: BTreeMap<CellRef, Held>,
}

impl HeldNotes {
    /// Holds the note of `op`, the op `run`, in place of the one an earlier op gave
    /// its cell. `totals` counts the notes of the session's sheets and the bytes
    /// they take.
    ///
    /// # Errors
    ///
    /// The refusals of [`Totals::add_note`].
    pub(super) fn hold(
        &mut self,
        run: &Run<'_>,
        op: NoteOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let bytes = of_note(&op);
        let replaced = self.notes.get(&op.at).map(|held| held.bytes);
        totals.add_note(bytes, replaced, run)?;
        let NoteOp { at, text, author } = op;
        let note = Note {
            cell: at,
            text,
            author,
        };
        let line = run.line;
        self.notes.insert(at, Held { line, note, bytes });
        Ok(())
    }

    /// How many notes are held.
    pub(super) fn count(&self) -> usize {
        self.notes.len()
    }

    /// What the notes held take in all.
    pub(super) fn bytes(&self) -> usize {
        self.notes.values().map(|held| held.bytes).sum()
    }

    /// The notes in the order of their ops.
    pub(super) fn given(self) -> Vec<Note> {
        let mut held: Vec<Held> = self.notes.into_values().collect();
        held.sort_by_key(|held| held.line);
        held.into_iter().map(|held| held.note).collect()
    }
}
