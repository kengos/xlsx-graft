//! [`unprefixed_params`]: the words of a formula that name a LET or LAMBDA
//! parameter and have no `_xlpm.` in front, which Excel saves them with.

use crate::{Call, Formula, Location, Name, Param, Span, Token, TokenKind};
use scan::{Found, Frame, Open, merged};
use std::collections::HashMap;

mod scan;

/// The words of `formula` to write `_xlpm.` before, as spans in ascending
/// order of their start, each once: the words in a call of LET or LAMBDA
/// that name a parameter, and the words in its scope that name the same
/// parameter. A word that has `_xlpm.` already is not one.
///
/// The calls are the ones of `LET` and `LAMBDA` that are not passed as a
/// value and have no sheet or book in front, with no prefix or `_xlfn.`,
/// `_xlws.` or `_xlfn._xlws.` (letter case aside), whose name is followed by
/// `(` (whitespace between the name and `(` is allowed). Arguments are cut at
/// the commas that are directly in the call (not inside a `()` or `{}` of an
/// argument), up to the `)` that closes it, or the end of the formula when
/// none does. A `}` directly in the call closes nothing and is part of the
/// argument.
///
/// - **A parameter**: an argument that is one word, which `Facts::names` has
///   as a name or `Facts::params` has as a `_xlpm.` word. In a LAMBDA, every
///   argument but the last. In a LET, the arguments at even places (from 0)
///   before the last; the arguments between are their values.
/// - **Its scope**: for a LAMBDA, the last argument. For a LET, from the
///   argument after the parameter's value up to the last argument, so the
///   value of a parameter does not name that parameter.
/// - **A word in the scope**: a name (`Facts::names`), or a call that has no
///   prefix and is not passed (`f(2)`, a parameter called), with no sheet or
///   book in front, that is the parameter's name in upper case. A call whose
///   name is a parameter's name (`f(2)` in `LET(f,…,f(2))`) is a use of the
///   parameter, so the caller that puts the prefixes on (`prepare` of
///   `xlsx_graft_write::formula`) does not look it up in the compat table.
///
/// A parameter defined again inside its scope makes no difference to which
/// words are reported: a word is reported when it is in the scope of any
/// definition of its name.
///
/// The formula's tokens are read once, with the calls and the `(` and `{`
/// still open kept on a stack (no recursion); the scopes of each name are
/// then sorted and merged, and each word is looked up among them by binary
/// search: O(n log n) in the number of tokens.
#[must_use]
pub fn unprefixed_params(formula: &Formula) -> Vec<Span> {
    let facts = &formula.facts;
    let binders: HashMap<usize, bool> = (facts.calls.iter().filter(|call| binds(call)))
        .map(|call| (call.span.start, call.name == "LAMBDA"))
        .collect();
    let names: HashMap<usize, &Name> = (facts.names.iter())
        .filter(|name| name.location == Location::default())
        .map(|name| (name.span.start, name))
        .collect();
    let params: HashMap<usize, &Param> = (facts.params.iter())
        .map(|param| (param.span.start, param))
        .collect();
    let mut found = Found {
        names: &names,
        params: &params,
        scopes: HashMap::new(),
        spans: Vec::new(),
    };
    let mut stack: Vec<Frame> = Vec::new();
    let mut previous: Option<Token> = None;
    let tokens = (formula.tokens.iter()).filter(|token| token.kind != TokenKind::Whitespace);
    for token in tokens {
        match token.kind {
            TokenKind::OpenParen | TokenKind::OpenBrace => {
                let call = previous.filter(|_| token.kind == TokenKind::OpenParen);
                let call = call.and_then(|word| {
                    let lambda = *binders.get(&word.span.start)?;
                    Some(Open::new(lambda, word.span.end))
                });
                if let Some(Frame::Call(open)) = stack.last_mut() {
                    // Count the `(` or `{` and what is inside it as two
                    // tokens, so that the argument is not one word.
                    open.count = open.count.saturating_add(2);
                }
                stack.push(call.map_or(Frame::Plain, Frame::Call));
            }
            TokenKind::CloseParen => {
                if let Some(Frame::Call(open)) = stack.pop() {
                    found.close(open, token.span.start);
                }
            }
            TokenKind::CloseBrace => match stack.last_mut() {
                Some(Frame::Call(open)) => open.add(*token),
                Some(Frame::Plain) => {
                    stack.pop();
                }
                None => {}
            },
            TokenKind::Comma => {
                if let Some(Frame::Call(open)) = stack.last_mut() {
                    open.split(*token);
                }
            }
            _ => {
                if let Some(Frame::Call(open)) = stack.last_mut() {
                    open.add(*token);
                }
            }
        }
        previous = Some(*token);
    }
    while let Some(frame) = stack.pop() {
        if let Frame::Call(open) = frame {
            found.close(open, formula.text.len());
        }
    }
    let words = (names.values().map(|name| (name.name.as_str(), name.span))).chain(
        (facts.calls.iter())
            .filter(|call| !call.passed && call.prefix.is_empty())
            .filter(|call| call.location == Location::default())
            .map(|call| (call.name.as_str(), call.span)),
    );
    let scopes = merged(found.scopes);
    let mut spans = found.spans;
    spans.extend(words.filter_map(|(name, span)| {
        let scopes = scopes.get(name)?;
        // The last scope that starts at or before the word is the only one
        // that can hold it: the scopes are disjoint.
        let before = scopes.partition_point(|&(from, _)| from <= span.start);
        let (_, to) = scopes.get(before.checked_sub(1)?)?;
        (span.end <= *to).then_some(span)
    }));
    spans.sort_by_key(|span| span.start);
    spans.dedup();
    spans
}

/// Whether `call` is a call of LET or LAMBDA whose arguments define names.
fn binds(call: &Call) -> bool {
    let prefix_ok = ["", "_xlfn.", "_xlws.", "_xlfn._xlws."]
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(&call.prefix));
    !call.passed
        && call.location == Location::default()
        && prefix_ok
        && matches!(call.name.as_str(), "LET" | "LAMBDA")
}

#[cfg(test)]
mod tests;
