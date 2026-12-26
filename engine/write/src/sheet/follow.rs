//! The formulas a rule added to a worksheet holds, until it is written:
//! each is kept between marks that say how many renames and deletes were made
//! before the rule was added, and a [`Follower`] applies the later ones and
//! removes the marks as the rules are written. Nothing here depends on the
//! kind of the rule.
//!
//! A marked formula is `0x01`, the number of the renames and deletes made
//! before the rule was added, `,`, the line given to `added_after`, `0x02`,
//! the text of the formula as XML has it, and `0x03`. XML holds none of the
//! three characters, and a formula that has one has it written as `_xHHHH_`,
//! so they are found in no other place of an element the engine wrote.

use crate::error::WriteError;
use crate::formula::MAX_FORMULA_UNITS;
use crate::structure::SheetChanges;
use crate::xstring::escaped;
use std::io::{self, Write};
use xlsx_graft_cell::xml_text;

const START: u8 = 1;
const TEXT: u8 = 2;
const END: u8 = 3;

/// The change count and the line given to `added_after`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::sheet) struct Mark {
    /// How many renames and deletes were made before the rule was added.
    pub(in crate::sheet) change_count: usize,
    /// The number the caller knows the call by, for
    /// [`WriteError::RuleFormulaTooLong`].
    pub(in crate::sheet) line: u64,
}

/// Writes the first mark of a formula and what `mark` holds: the text of the
/// formula, as XML has it, and [`close_mark`] come after it. With no `mark`,
/// nothing is written.
///
/// # Errors
///
/// The error of `out`.
pub(in crate::sheet) fn open_mark(out: &mut dyn Write, mark: Option<Mark>) -> io::Result<()> {
    let Some(Mark { change_count, line }) = mark else {
        return Ok(());
    };
    out.write_all(&[START])?;
    write!(out, "{change_count},{line}")?;
    out.write_all(&[TEXT])
}

/// Writes the last mark of a formula; nothing with no `mark`.
///
/// # Errors
///
/// The error of `out`.
pub(in crate::sheet) fn close_mark(out: &mut dyn Write, mark: Option<Mark>) -> io::Result<()> {
    mark.map_or(Ok(()), |_| out.write_all(&[END]))
}

/// The writer the rules added are written through: what is outside the marks
/// goes to `out` at once, and a marked formula is held until its end, then
/// written without its marks and with the renames and deletes made after it
/// applied (with no changes, as it is). Call [`finish`](Self::finish) at the
/// end.
pub(in crate::sheet) struct Follower<'a> {
    out: &'a mut dyn Write,
    changes: Option<&'a SheetChanges>,
    /// The bytes of the marked formula being read, after its first mark.
    held: Option<Vec<u8>>,
    /// Why a formula could not be written.
    failed: Option<WriteError>,
}

impl<'a> Follower<'a> {
    pub(in crate::sheet) fn new(out: &'a mut dyn Write, changes: Option<&'a SheetChanges>) -> Self {
        Self {
            out,
            changes,
            held: None,
            failed: None,
        }
    }

    /// The result of what `written` wrote through this writer.
    ///
    /// # Errors
    ///
    /// The first of these that applies: the error of a write through this
    /// writer, which is [`WriteError::RuleFormulaTooLong`] for a formula that
    /// the changes make longer than [`MAX_FORMULA_UNITS`],
    /// [`WriteError::Io`] for a mark that cannot be read, and, when writing to
    /// `out` fails, the `WriteError` that error carries, else
    /// [`WriteError::Io`]; the error of `written`; [`WriteError::Io`] for a
    /// formula with no last mark.
    pub(in crate::sheet) fn finish(
        self,
        written: Result<(), WriteError>,
    ) -> Result<(), WriteError> {
        if let Some(error) = self.failed {
            return Err(error);
        }
        written?;
        self.held.map_or(Ok(()), |_| Err(broken()))
    }
}

impl Follower<'_> {
    /// Reads `bytes`, which may start or end inside a marked formula.
    fn read(&mut self, mut bytes: &[u8]) -> Result<(), WriteError> {
        while !bytes.is_empty() {
            let mark = if self.held.is_some() { END } else { START };
            let mut split = bytes.splitn(2, |&byte| byte == mark);
            let before = split.next().unwrap_or_default();
            let after = split.next();
            match self.held.as_mut() {
                Some(held) => held.extend_from_slice(before),
                None if before.contains(&TEXT) || before.contains(&END) => return Err(broken()),
                None => self.out.write_all(before)?,
            }
            let Some(after) = after else {
                break;
            };
            match self.held.take() {
                Some(held) => self.formula(&held)?,
                None => self.held = Some(Vec::new()),
            }
            bytes = after;
        }
        Ok(())
    }

    /// Writes the formula of `held`, the bytes between the first and the last
    /// mark.
    fn formula(&mut self, held: &[u8]) -> Result<(), WriteError> {
        let (mark, text) = parse(held).ok_or_else(broken)?;
        let changes = self.changes;
        let followed = changes.and_then(|c| c.follow(&unescaped(text), mark.change_count));
        let Some(followed) = followed else {
            self.out.write_all(text.as_bytes())?;
            return Ok(());
        };
        if followed.encode_utf16().count() > MAX_FORMULA_UNITS {
            return Err(WriteError::RuleFormulaTooLong {
                line: mark.line,
                limit: MAX_FORMULA_UNITS,
            });
        }
        xml_text(&escaped(&followed), |piece| {
            self.out.write_all(piece.as_bytes())
        })?;
        Ok(())
    }
}

impl Write for Follower<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.read(bytes) {
            Ok(()) => Ok(bytes.len()),
            Err(error) => {
                self.failed = Some(error);
                Err(io::Error::other("a formula could not be written"))
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// The mark and the text of `held`; `None` when it is not a number, `,`, a
/// number, `0x02` and text with no mark in it.
fn parse(held: &[u8]) -> Option<(Mark, &str)> {
    let (head, text) = std::str::from_utf8(held).ok()?.split_once('\u{2}')?;
    let (change_count, line) = head.split_once(',')?;
    let mark = Mark {
        change_count: change_count.parse().ok()?,
        line: line.parse().ok()?,
    };
    (!text.contains(['\u{1}', '\u{2}'])).then_some((mark, text))
}

/// `text`, XML that `xml_text` wrote, with its references undone.
fn unescaped(text: &str) -> String {
    // `&amp;` last: what it gives is not a reference to undo.
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#13;", "\r")
        .replace("&amp;", "&")
}

/// The error of a mark that cannot be read: the scratch storage gave back
/// other bytes than were stored.
fn broken() -> WriteError {
    let message = "the mark of a formula held for a worksheet cannot be read";
    WriteError::Io(io::Error::new(io::ErrorKind::InvalidData, message))
}

#[cfg(test)]
mod tests;
