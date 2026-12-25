//! [`FormulaText`]: the text of a formula read from a part, gathered piece
//! by piece by a [`FormulaBuffer`] that holds it to a limit.

use crate::schema::unescaped;

/// The text of a formula as a part holds it: of a defined name, or of a
/// cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormulaText {
    /// The whole formula, its `_xHHHH_` escapes undone.
    Whole(String),
    /// The formula is longer than the limit it is read under, and none of it
    /// is kept.
    TooLong,
}

/// The pieces of one formula's text, joined while they fit the limit.
#[derive(Debug)]
pub(crate) struct FormulaBuffer {
    text: String,
    /// The most bytes of text kept, counted before the escapes are undone.
    max: usize,
    /// Whether the text passed `max`.
    over: bool,
}

impl FormulaBuffer {
    /// An empty formula of at most `max` bytes.
    pub(crate) fn new(max: usize) -> Self {
        Self {
            text: String::new(),
            max,
            over: false,
        }
    }

    /// Adds `piece` to the text, dropping the whole text once it would be
    /// longer than the limit.
    pub(crate) fn push(&mut self, piece: &str) {
        self.over = self.over || piece.len() > self.max.saturating_sub(self.text.len());
        if self.over {
            self.text = String::new();
        } else {
            self.text.push_str(piece);
        }
    }

    /// The formula of the pieces added.
    pub(crate) fn finish(self) -> FormulaText {
        if self.over {
            FormulaText::TooLong
        } else {
            FormulaText::Whole(unescaped(&self.text))
        }
    }
}
