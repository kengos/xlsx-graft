//! Ranges: columns (`A:C`) or rows (`1:3`), the cell that ends a range
//! started by a cell right after a prefix (`Sheet1!A1:B2`), whose location
//! and operand it takes from that cell, and the cell with a prefix of its
//! own that ends a range (`Sheet1!A1:Sheet1!B2`), which extends the operand
//! of the previous prefix.

use super::Walker;
use crate::facts::word::{is_column, is_row};
use crate::{Location, ReferenceKind, Token, TokenKind};

impl Walker<'_> {
    /// Columns (`A:C`) or rows (`1:3`), when `first` starts either; the
    /// number of tokens they take. Not when a `(` follows: `A:T(1)` calls
    /// `T`.
    pub(super) fn range(&mut self, first: Token, location: Location) -> Option<usize> {
        let last = self.peek(2).filter(|_| {
            self.kind(1) == Some(TokenKind::Colon) && self.kind(3) != Some(TokenKind::OpenParen)
        })?;
        let (from, to) = (self.text(first), self.text(last));
        let kind = if is_column(from) && is_column(to) {
            ReferenceKind::Columns
        } else if is_row(from) && is_row(to) {
            ReferenceKind::Rows
        } else {
            return None;
        };
        self.reference(
            kind,
            location,
            &format!("{from}:{to}"),
            first.span.start,
            last,
        );
        Some(3)
    }

    /// The location of the cell that starts the range the cell being read
    /// ends, when that one came right after its prefix: `Sheet2` for `B2`
    /// in `Sheet2!A1:B2`. Looked up from the end, so only a cell gets it,
    /// and a sheet name is copied twice at most, however long the chain.
    pub(super) fn range_start(&self) -> Option<Location> {
        let colon = self.behind(1).filter(|t| t.kind == TokenKind::Colon)?;
        self.behind(3).filter(|t| t.kind == TokenKind::Bang)?;
        let start = self.facts.references.last()?;
        (start.kind == ReferenceKind::Cell && start.span.end == colon.span.start)
            .then(|| start.location.clone())
    }

    /// The token `back` before the one being read.
    pub(super) fn behind(&self, back: usize) -> Option<Token> {
        let at = self.at.checked_sub(back)?;
        self.tokens.get(at).copied()
    }

    /// The cell being read ends a range that starts with the cell right
    /// after a prefix (`Sheet1!A1:B2`): the operand of that prefix, the last
    /// one read, ends with this cell. So does the operand of the prefix
    /// before it, when that operand ends with the same first cell: in
    /// `Sheet1!S1:S3!A1:B2`, the operand of `Sheet1!` holds `S3!A1`, and
    /// `S3!A1:B2` is one range of cells.
    pub(super) fn extend_range(&mut self, end: usize) {
        let first = self.behind(2).map(|token| token.span.end);
        let index = self.facts.sheet_prefixes.len().saturating_sub(1);
        if self.move_end(index, first, end) {
            self.ended = Some(index);
            if let Some(previous) = index.checked_sub(1) {
                self.move_end(previous, first, end);
            }
        }
    }

    /// Moves the end of the operand of the prefix `index` from `from` to
    /// `to`, when the operand ends at `from`; whether it did.
    fn move_end(&mut self, index: usize, from: Option<usize>, to: usize) -> bool {
        let operand = (self.facts.sheet_prefixes.get_mut(index))
            .and_then(|prefix| prefix.operand.as_mut())
            .filter(|operand| Some(operand.end) == from);
        operand.map(|operand| operand.end = to).is_some()
    }

    /// When the cell being read has a prefix of its own and ends a range
    /// whose first cell is the whole operand of the previous prefix, with
    /// the `:` right after that first cell (`Sheet1!A1:Sheet1!B2`), the
    /// operand of the previous prefix is extended to the end of the cell
    /// being read, so the operand holds the second prefix.
    pub(super) fn extend_prefixed_range(&mut self, end: usize) {
        if let Some(operand) = self
            .prefixed_range_start()
            .and_then(|index| self.facts.sheet_prefixes.get_mut(index))
            .and_then(|prefix| prefix.operand.as_mut())
        {
            operand.end = end;
        }
    }

    /// The index of the previous prefix, when its operand is a cell with a
    /// `:` right after the cell, the `:` is the token before the prefix of
    /// the cell being read, and the operand of the prefix before the
    /// previous prefix does not already end with the cell that is the
    /// operand of the previous prefix. When it does, extending the operand
    /// of the previous prefix to the end of the cell being read would take
    /// that operand past the end of the operand of the prefix before the
    /// previous prefix, and the spans from each of the two prefixes to the
    /// end of its operand would overlap without one holding the other: in
    /// `Sheet1!A1:Sheet1!B2:Sheet1!C3`, whose first operand ends with `B2`,
    /// the second operand stays `B2`. Only the prefix before the previous
    /// prefix is looked at: the operands that end with the same cell are at
    /// most two, the one of the prefix right before the cell and the one of
    /// the prefix before that, which holds the cell as the second cell of
    /// its range.
    fn prefixed_range_start(&self) -> Option<usize> {
        let current = self.prefix?;
        let start = self.facts.sheet_prefixes.get(current)?.span.start;
        // A prefix is at most five tokens (`[1]Sheet1:Sheet2!`), so the
        // search reads at most six tokens back.
        let colon = (self.tokens.get(..self.at)?.iter().rev())
            .find(|token| token.span.end <= start)
            .filter(|token| token.kind == TokenKind::Colon)?;
        let cell = (self.facts.references.last())
            .filter(|cell| cell.kind == ReferenceKind::Cell && cell.span.end == colon.span.start)?
            .span;
        let before = current.checked_sub(1)?;
        let operand = self.facts.sheet_prefixes.get(before)?.operand?;
        let held = (before.checked_sub(1))
            .and_then(|outer| self.facts.sheet_prefixes.get(outer)?.operand)
            .is_some_and(|outer| outer.end == cell.end);
        (operand == cell && !held).then_some(before)
    }
}
