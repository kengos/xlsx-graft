//! The notes that `note` ops added, in the parts of each sheet, once the sheet ops
//! are applied and the sheets added have their parts.

use super::super::book::{SheetPlace, SheetWithNotes};
use super::super::stop::Stop;
use super::tables::AddedParts;
use std::io::{Read, Seek};
use xlsx_graft_write::notes::NoteParts;
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::{PackageEdit, WriteError};

/// Gives each sheet of `notes` its notes with `parts`, which writes them into
/// `edit`, and has it name the part of their frames when that is a new one: the
/// worksheet of a sheet the session added, whose part is in `added`, or the edit of
/// `sheet_edits` for a worksheet the workbook had.
///
/// # Errors
///
/// `Stop::Failed` for the error of a part added or read, and for a note with no
/// `parts`: a `note` op opens the structure edit that gives them, so a note
/// without one is a mistake of the engine, and it is not left out without a word.
pub(super) fn add_notes<R: Read + Seek>(
    parts: Option<NoteParts>,
    notes: Vec<SheetWithNotes>,
    added: &AddedParts,
    sheet_edits: &mut [SheetEdit],
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), Stop> {
    let Some(mut parts) = parts else {
        let note = notes.first().map(|_| Stop::unopened("a note"));
        return note.map_or(Ok(()), Err);
    };
    for SheetWithNotes { place, had, notes } in notes {
        match place {
            SheetPlace::Added(name, shared) => {
                let part = added.get(&name);
                let part = part.ok_or(WriteError::PartMissing { name })?;
                let mut sheet = shared.borrow_mut();
                let columns = sheet.column_spans();
                sheet.legacy_drawing = parts.add(edit, part, had, notes, &columns)?;
            }
            SheetPlace::Existing(index, part) => {
                let name = part.to_string();
                let sheet = sheet_edits.get_mut(index);
                let sheet = sheet.ok_or(WriteError::PartMissing { name })?;
                let columns = sheet.column_spans(edit.package_mut())?;
                let id = parts.add(edit, &part, had, notes, &columns)?;
                id.into_iter().for_each(|id| sheet.set_legacy_drawing(id));
            }
        }
    }
    Ok(())
}
