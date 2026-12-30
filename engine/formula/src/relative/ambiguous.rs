//! Whether shifting what the facts state as references could write a wrong
//! formula. Each word in the form of a cell, each `!`, each `:` and each
//! sheet prefix of two sheets has a list of the places it is allowed in, and
//! so has what comes right after whole columns or rows; a formula with one
//! anywhere else is ambiguous.

mod positions;
mod references;

use crate::facts::word::{is_column, is_row};
use crate::{Facts, ReferenceKind, Span, Token, TokenKind};
use positions::Positions;
use references::{
    has_columns_or_rows_whose_last_word_may_be_longer, has_reference_to_a_book_without_a_sheet,
};

/// Whether `text`, lexed to `tokens` that state `facts`, has something
/// outside the places it is allowed in.
pub(super) fn is_ambiguous(text: &str, tokens: &[Token], facts: &Facts) -> bool {
    if has_columns_or_rows_whose_last_word_may_be_longer(text, tokens, facts) {
        return true;
    }
    let tokens: Vec<Token> = (tokens.iter().copied())
        .filter(|token| token.kind != TokenKind::Whitespace)
        .collect();
    let formula = Formula {
        text,
        tokens: &tokens,
        positions: Positions::new(facts),
    };
    (tokens.iter().enumerate()).any(|(index, &token)| formula.is_out_of_place(index, token))
        || has_reference_to_a_book_without_a_sheet(facts)
        || formula.has_two_sheets_without_a_reference(facts)
}

/// The formula being checked.
struct Formula<'a> {
    text: &'a str,
    /// The tokens, whitespace left out.
    tokens: &'a [Token],
    positions: Positions,
}

impl Formula<'_> {
    /// Whether `token`, the one at `index`, is a word, `!` or `:` outside the
    /// places that kind of token is allowed in.
    fn is_out_of_place(&self, index: usize, token: Token) -> bool {
        match token.kind {
            TokenKind::Word => !self.is_allowed_word(token.span),
            // A `!` ends a sheet prefix, or follows an external book.
            TokenKind::Bang => {
                !self.positions.is_prefix_end(token.span.end)
                    && !self.positions.is_book_end(token.span.start)
            }
            TokenKind::Colon => !self.is_allowed_colon(index, token.span),
            _ => false,
        }
    }

    /// A word holds no space of Unicode (the lexer reads only space, tab, CR
    /// and LF as whitespace), and one in the form of a cell starts a cell
    /// reference or is followed by `(`.
    fn is_allowed_word(&self, span: Span) -> bool {
        let word = self.text.get(span.start..span.end).unwrap_or("");
        let starts_cell =
            self.positions.reference_starting_at(span.start) == Some(ReferenceKind::Cell);
        !word.contains(char::is_whitespace)
            && (!has_cell_form(word) || starts_cell || self.is_followed_by_paren(span))
    }

    /// A `:` is part of whole columns, whole rows or a sheet prefix, or is
    /// the range operator between two operands that give cells.
    fn is_allowed_colon(&self, index: usize, colon: Span) -> bool {
        let left = index.checked_sub(1).and_then(|at| self.tokens.get(at));
        let right = self.tokens.get(index.saturating_add(1));
        self.positions.is_in_columns_rows_or_prefix(colon)
            || (left.is_some_and(|&token| self.can_end_before_colon(token))
                && right.is_some_and(|&token| self.can_start_after_colon(token)))
    }

    /// Whether `token` ends a cell or table reference, or is a `)`.
    fn can_end_before_colon(&self, token: Token) -> bool {
        token.kind == TokenKind::CloseParen
            || matches!(
                self.positions.reference_ending_at(token.span.end),
                Some(ReferenceKind::Cell | ReferenceKind::Table)
            )
    }

    /// Whether `token` starts a cell or table reference, parentheses, a call,
    /// or a sheet prefix with a cell after it.
    fn can_start_after_colon(&self, token: Token) -> bool {
        token.kind == TokenKind::OpenParen
            || (token.kind == TokenKind::Word && self.is_followed_by_paren(token.span))
            || matches!(
                self.positions.reference_starting_at(token.span.start),
                Some(ReferenceKind::Cell | ReferenceKind::Table)
            )
            || (self.positions.prefix_starting_at(token.span.start))
                .is_some_and(|prefix| self.reference_after(prefix) == Some(ReferenceKind::Cell))
    }

    /// The kind of the reference that starts at the token after `prefix`.
    fn reference_after(&self, prefix: Span) -> Option<ReferenceKind> {
        let after = self
            .tokens
            .partition_point(|token| token.span.start < prefix.end);
        let token = self.tokens.get(after)?;
        self.positions.reference_starting_at(token.span.start)
    }

    /// Whether a sheet prefix of two sheets has no cell, column or row right
    /// after it: in `A:S!C`, `A:S!` may be read as the column `A` and a
    /// range.
    fn has_two_sheets_without_a_reference(&self, facts: &Facts) -> bool {
        (facts.sheet_prefixes.iter())
            .filter(|prefix| prefix.last.is_some())
            .any(|prefix| {
                !matches!(
                    self.reference_after(prefix.span),
                    Some(ReferenceKind::Cell | ReferenceKind::Columns | ReferenceKind::Rows)
                )
            })
    }

    /// Whether a `(` comes right after `span`.
    fn is_followed_by_paren(&self, span: Span) -> bool {
        self.text
            .get(span.end..)
            .is_some_and(|rest| rest.starts_with('('))
    }
}

/// Whether `word` has the form of a cell, with any number of zeros before the
/// row: `A1`, `$XFD$1048576`, `A00000001`.
fn has_cell_form(word: &str) -> bool {
    let word = word.strip_prefix('$').unwrap_or(word);
    let row = word.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let column = word.strip_suffix(row).unwrap_or("");
    let digits = row.strip_prefix('$').unwrap_or(row);
    is_column(column) && is_row(digits.trim_start_matches('0'))
}
