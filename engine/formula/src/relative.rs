//! [`RelativeFormula`]: a formula read once, then written with its relative
//! references moved by a number of columns and rows, as Excel moves them
//! when it fills a formula into another cell.

mod ambiguous;
mod unshiftable;
mod word;

use crate::facts::word::{MAX_COLUMN, MAX_ROW};
use crate::token::is_space;
use crate::{ReferenceKind, Splice, facts, lexer, unescape};
use word::{Extent, Word, column_name};

pub use unshiftable::Unshiftable;

/// A formula that [`RelativeFormula::shifted`] can write with its relative
/// references shifted.
///
/// It keeps the text and, for each word of a reference that has a column or
/// row without `$`, the byte the word starts at.
#[derive(Debug, Clone)]
pub struct RelativeFormula {
    text: String,
    /// Where each word of a reference with a relative column or row starts,
    /// in ascending order.
    words: Box<[usize]>,
    /// The smallest and largest relative column, if any.
    columns: Option<Extent>,
    /// The smallest and largest relative row, if any.
    rows: Option<Extent>,
}

impl RelativeFormula {
    /// Reads `text`, a formula with no leading `=` whose `_xHHHH_` escapes
    /// are decoded already. It is not decoded again: an `_x0041_` in it is
    /// seven characters, not `A`. An `_X0041_` (with an upper-case `X`) or an
    /// `_xD800_` (a surrogate) left in it makes it
    /// [`Unshiftable::Malformed`].
    ///
    /// Text that no correct formula has is not always refused (`2A1`,
    /// `"x"A1`, a `(` left open): what it states as references is shifted and
    /// the rest stays as it is.
    ///
    /// # Errors
    ///
    /// [`Unshiftable::Malformed`] or [`Unshiftable::Ambiguous`].
    pub fn read(text: String) -> Result<Self, Unshiftable> {
        if unescape::keeps_escape(&text) {
            return Err(Unshiftable::Malformed);
        }
        let (tokens, malformed) = lexer::lex(&text);
        let facts = facts::read(&text, &tokens, malformed);
        if !facts.malformed.is_empty() {
            return Err(Unshiftable::Malformed);
        }
        if ambiguous::is_ambiguous(&text, &tokens, &facts) {
            return Err(Unshiftable::Ambiguous);
        }
        let mut words = Vec::new();
        let (mut columns, mut rows) = (None, None);
        for reference in &facts.references {
            let (first, last) = (reference.span.start, reference.span.end);
            let starts = match reference.kind {
                ReferenceKind::Cell => [Some(first), None],
                ReferenceKind::Columns | ReferenceKind::Rows => {
                    [Some(first), second_word(&text, first, last)]
                }
                ReferenceKind::Table => [None, None],
            };
            for start in starts.into_iter().flatten() {
                let word = Word::read(&text, start);
                columns = Extent::with(columns, word.column);
                rows = Extent::with(rows, word.row);
                if [word.column, word.row].iter().flatten().any(|p| p.relative) {
                    words.push(start);
                }
            }
        }
        Ok(Self {
            text,
            words: words.into_boxed_slice(),
            columns,
            rows,
        })
    }

    /// The text with each column that has no `$` moved `columns` to the
    /// right, and each row that has no `$` moved `rows` down; a negative
    /// number moves left or up. Everything else is as it was, and the
    /// corners of a range are not put in order again (`A$5:A10` moved 7 up
    /// is `A$5:A3`). A moved column is written in upper case and a moved row
    /// with no leading zero. The text is at most five times as long as the
    /// one read.
    ///
    /// # Errors
    ///
    /// [`Unshiftable::OffSheet`].
    pub fn shifted(&self, columns: i64, rows: i64) -> Result<String, Unshiftable> {
        if !Extent::fits(self.columns, columns, MAX_COLUMN)
            || !Extent::fits(self.rows, rows, MAX_ROW)
        {
            return Err(Unshiftable::OffSheet);
        }
        let mut splice = Splice::new(&self.text);
        for &start in &self.words {
            let word = Word::read(&self.text, start);
            if let Some(part) = word.column.filter(|part| part.relative && columns != 0) {
                splice.replace(part.span, &column_name(moved(part.number, columns)));
            }
            if let Some(part) = word.row.filter(|part| part.relative && rows != 0) {
                splice.replace(part.span, &moved(part.number, rows).to_string());
            }
        }
        Ok(splice.finish())
    }
}

/// Where the word after the `:` of the columns or rows from `start` to `end`
/// of `text` starts: the first byte after the `:` that is not whitespace.
fn second_word(text: &str, start: usize, end: usize) -> Option<usize> {
    let (_, after) = text.get(start..end)?.split_once(':')?;
    Some(end.saturating_sub(after.trim_start_matches(is_space).len()))
}

/// The column or row `by` after `number`.
fn moved(number: u32, by: i64) -> u32 {
    u32::try_from(i64::from(number).saturating_add(by)).unwrap_or(0)
}

#[cfg(test)]
mod tests;
