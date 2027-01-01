//! `note`: a note on a cell of a sheet, read whole from its JSON: the cell
//! `at`, the `text` and the `author`, checked in that order.

use super::plain_text::{check_length, check_plain};
use super::{ContentOp, cell_at, text};
use crate::write::fields::{Object, OpFault};
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_xml::is_xml_char;

/// The most UTF-16 code units of the text of a note, as many as a cell holds.
const MAX_TEXT: usize = 32_767;

/// The most UTF-16 code units of the author of a note.
const MAX_AUTHOR: usize = 255;

/// How Excel marks the author of the text it keeps for a comment with replies.
const THREAD: &str = "tc=";

/// A `note` op.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct NoteOp {
    pub(in super::super) at: CellRef,
    /// The text, each of its lines ended by a line feed.
    pub(in super::super) text: String,
    /// The author, empty when the op gives none.
    pub(in super::super) author: String,
}

/// `note`.
pub(super) fn read(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    Ok(ContentOp::Note(NoteOp {
        at: cell_at(root)?,
        text: body(root)?,
        author: author(root)?,
    }))
}

/// The `text`, with a line feed for each `\r\n` and each `\r` left.
fn body(root: &Object<'_>) -> Result<String, OpFault> {
    let body = text(root, "text")?;
    let pointer = root.child("text");
    check_length(body, 1..=MAX_TEXT, &pointer)?;
    if !body.chars().all(is_xml_char) {
        let hint = "no characters that XML cannot hold";
        return Err(OpFault::at(OpReason::OutOfRange, &pointer, hint));
    }
    Ok(body.replace("\r\n", "\n").replace('\r', "\n"))
}

/// The `author`, empty when the op gives none.
fn author(root: &Object<'_>) -> Result<String, OpFault> {
    let author = root.string("author")?.unwrap_or_default();
    let pointer = root.child("author");
    check_plain(author, 0..=MAX_AUTHOR, &pointer)?;
    if author.starts_with(THREAD) {
        let hint = "not starting with tc=";
        return Err(OpFault::at(OpReason::OutOfRange, &pointer, hint));
    }
    Ok(author.to_owned())
}

#[cfg(test)]
mod tests;
