//! [`SheetEdit::notes`]: the parts of the notes of the sheet read as streams.
//! What they say is for `notes/found.rs` and `notes/existing.rs`.

use super::SheetEdit;
use super::relationship_numbers::Via;
use crate::error::WriteError;
use crate::notes::{NotesError, SheetNotes, comments, drawing, found};
use crate::scanned::{PartReader, scanned};
use crate::sheet::WorksheetChild;
use std::io::{Read, Seek};
use xlsx_graft_package::{Package, PartName, Presence};
use xlsx_graft_xml::{XmlLimits, XmlStreamError};

/// The name of the part `index` of `package`, when there is one, and what `scan`
/// makes of it.
fn part<R: Read + Seek, T>(
    package: &mut Package<R>,
    index: Option<usize>,
    limits: &XmlLimits,
    scan: fn(&mut PartReader<'_>) -> Result<Option<T>, XmlStreamError>,
) -> Result<Option<(PartName, T)>, NotesError> {
    let name = index.and_then(|index| Some((index, package.parts().get(index)?.name().clone())));
    let Some((index, name)) = name else {
        return Ok(None);
    };
    match scanned(package, index, limits, scan)? {
        Some(held) => Ok(Some((name, held))),
        None => Err(NotesError::Unsupported { part: name }),
    }
}

impl SheetEdit {
    /// The notes the sheet has, read from `package`, the one the sheet was
    /// opened from.
    ///
    /// # Errors
    ///
    /// [`NotesError::Unsupported`] when a note cannot be added to them:
    ///
    /// - the sheet keeps its `legacyDrawing` in an `mc:AlternateContent`;
    /// - the sheet has more than one relationship to a part of texts, or one to
    ///   what is outside the package, or its `legacyDrawing` (or one of several)
    ///   names no VML part;
    /// - another sheet targets one of the parts;
    /// - a part cannot be read to its end as the part it is meant to be, or an
    ///   `mc:AlternateContent` is around the `authors` or the `commentList` or
    ///   a child of one;
    /// - no numbers are left for the shapes of 65,536 notes.
    ///
    /// [`NotesError::Write`] with [`WriteError::PartMissing`] when `package` has
    /// no part of the sheet, and with [`WriteError::Io`] when reading it fails.
    pub fn notes<R: Read + Seek>(
        &self,
        package: &mut Package<R>,
    ) -> Result<SheetNotes, NotesError> {
        let name = &self.part;
        let unsupported = |part| NotesError::Unsupported { part };
        if self.veiled(&[WorksheetChild::LegacyDrawing]).is_some() {
            return Err(unsupported(name.clone()));
        }
        let Presence::Part(sheet) = package.find(name) else {
            let name = name.to_string();
            return Err(WriteError::PartMissing { name }.into());
        };
        let named = self.legacy_drawing.held.map(|via| match via {
            Via::Relationship(number) => usize::try_from(number).ok(),
            Via::Nothing | Via::Unknown => None,
        });
        let parts = found(package.parts(), sheet, named).map_err(unsupported)?;
        let limits = &self.limits.xml;
        Ok(SheetNotes {
            comments: part(package, parts.comments, limits, comments)?,
            drawing: part(package, parts.drawing, limits, drawing)?,
        })
    }
}
