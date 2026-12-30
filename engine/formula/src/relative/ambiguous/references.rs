//! Whether a stated cell, column or row may be part of something else.

use crate::{Facts, ReferenceKind, Token, TokenKind};

/// Whether a cell, column or row is stated in an external book with no sheet
/// (`[1]!A1`): after a book with no sheet, `A1` is a defined name or a DDE
/// item of that book, not a cell.
pub(super) fn has_reference_to_a_book_without_a_sheet(facts: &Facts) -> bool {
    facts.references.iter().any(|reference| {
        reference.kind != ReferenceKind::Table
            && reference.location.book.is_some()
            && reference
                .location
                .sheet
                .as_deref()
                .is_none_or(str::is_empty)
    })
}

/// Whether whole columns or whole rows are followed directly by something
/// that may make their last word part of a longer operand: in `A:T[a]`,
/// `T[a]` can be a table, and in `1:3A!B1`, `3A` can be a sheet. `tokens`
/// are all the tokens of `text`, whitespace included.
pub(super) fn has_columns_or_rows_whose_last_word_may_be_longer(
    text: &str,
    tokens: &[Token],
    facts: &Facts,
) -> bool {
    (facts.references.iter())
        .filter(|r| matches!(r.kind, ReferenceKind::Columns | ReferenceKind::Rows))
        .any(|reference| {
            let after = tokens.partition_point(|token| token.span.start < reference.span.end);
            tokens
                .get(after)
                .is_some_and(|&token| !can_follow_columns_or_rows(text, token))
        })
}

/// Whether `token` can come right after whole columns or whole rows: it can
/// when it is a space, `,`, `;`, `)`, `}` or an operator (`#` is not one of
/// the allowed operators). The end of the formula is allowed too, and is not
/// passed to this function.
fn can_follow_columns_or_rows(text: &str, token: Token) -> bool {
    match token.kind {
        TokenKind::Operator => text.get(token.span.start..token.span.end) != Some("#"),
        kind => matches!(
            kind,
            TokenKind::Whitespace
                | TokenKind::Comma
                | TokenKind::Semicolon
                | TokenKind::CloseParen
                | TokenKind::CloseBrace
        ),
    }
}
