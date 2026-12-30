//! What the checks of a rule formula ask of its tokens: which are in the
//! arguments of a function, which are not whitespace, and which are inside
//! the parentheses around the whole formula.

use xlsx_graft_formula::{Token, TokenKind};

/// For each token of `tokens`, whether the innermost `(` open before it is
/// that of a call: one right after a word or any `)`, the value of which may
/// be called. Any other `(` groups, and a token with no `(` open before it is
/// in no call.
pub(super) fn in_arguments(tokens: &[Token]) -> Vec<bool> {
    let mut open: Vec<bool> = Vec::new();
    let mut before = None;
    tokens
        .iter()
        .map(|token| {
            let inside = open.last() == Some(&true);
            match token.kind {
                TokenKind::OpenParen => open.push(matches!(
                    before,
                    Some(TokenKind::Word | TokenKind::CloseParen)
                )),
                TokenKind::CloseParen => {
                    open.pop();
                }
                _ => {}
            }
            before = Some(token.kind);
            inside
        })
        .collect()
}

/// The tokens of `tokens` other than whitespace.
pub(super) fn but_space(tokens: &[Token]) -> Vec<Token> {
    (tokens.iter())
        .filter(|token| token.kind != TokenKind::Whitespace)
        .copied()
        .collect()
}

/// `tokens`, none of which is whitespace, without the pairs of parentheses
/// around them: as many are taken off each end as the fewer of the `(` they
/// start with and the `)` they end with.
pub(super) fn inside_parentheses(tokens: &[Token]) -> &[Token] {
    let opened = (tokens.iter())
        .take_while(|token| token.kind == TokenKind::OpenParen)
        .count();
    let closed = (tokens.iter().rev())
        .take_while(|token| token.kind == TokenKind::CloseParen)
        .count();
    let around = opened.min(closed);
    tokens
        .get(around..tokens.len().saturating_sub(around))
        .unwrap_or_default()
}
