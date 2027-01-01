//! The notes of a sheet: what Excel shows as a "note", a text on a cell
//! (`comment`, ECMA-376-1:2016 §18.7.3) with a frame drawn for it (a `v:shape`
//! of a VML part, ECMA-376-4:2016 §19.1.2.19, which its `x:ClientData` of
//! §19.4.2.12 puts on the cell). A comment with replies, which Excel keeps in
//! another part, is none of them.
//!
//! [`SheetEdit::notes`](crate::sheet::SheetEdit::notes) reads what a sheet of
//! the workbook has, and [`NoteParts::add`] gives a sheet its [`Note`]s: it
//! changes the two parts of the sheet, or adds those it lacks with their
//! relationships. The caller then gives the worksheet the `Id` returned
//! ([`SheetEdit::set_legacy_drawing`](crate::sheet::SheetEdit::set_legacy_drawing)
//! or [`NewWorksheet::legacy_drawing`](crate::sheet::NewWorksheet::legacy_drawing)).
//! VML is of Transitional workbooks alone: a Strict one is the caller's to
//! refuse.
//!
//! - **`notes/existing.rs`**: what the two parts hold, read as streams, of which
//!   no text is kept.
//! - **`notes/found.rs`**: which parts they are.
//! - **`notes/comments.rs`** and **`notes/vml.rs`**: the two parts, written new
//!   or again.
//! - **`notes/anchor.rs`**: where the frame of a note is.
//! - **`notes/parts.rs`**: the names of the parts and their relationships.

mod anchor;
mod comments;
mod existing;
mod found;
mod parts;
mod vml;

use crate::WriteError;
pub(crate) use existing::{comments, drawing};
pub use found::SheetNotes;
pub(crate) use found::found;
pub use parts::NoteParts;
use thiserror::Error;
use xlsx_graft_cell::CellRef;
use xlsx_graft_package::PartName;

/// A note to add to a sheet, or to put in place of the one its cell has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// The cell.
    pub cell: CellRef,
    /// The text, whose lines end with a line feed. Excel takes at most 32,767
    /// UTF-16 code units, which is the caller's to check.
    pub text: String,
    /// The author, which may be empty. The caller gives none that
    /// [`is_thread_author`] is true of.
    pub author: String,
}

/// The most notes a sheet is given in one edit, which is the caller's to check:
/// numbers are left for the shapes of as many.
pub const MAX_ADDED: u32 = 65_536;

/// Whether `author` marks the text that Excel keeps for a comment with replies,
/// and so is none a [`Note`] may have.
#[must_use]
pub fn is_thread_author(author: &str) -> bool {
    author.starts_with("tc=")
}

/// Why the notes of a sheet of the workbook cannot be read.
#[derive(Debug, Error)]
pub enum NotesError {
    /// A note cannot be added to what the sheet has.
    #[error("a note cannot be added to `{part}`")]
    Unsupported {
        /// The part that says so: the one of the texts, of the frames or of the
        /// sheet, or its Relationships part.
        part: PartName,
    },
    /// The package could not be read.
    #[error(transparent)]
    Write(#[from] WriteError),
}

#[cfg(test)]
mod tests;
