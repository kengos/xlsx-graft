//! [`unprefixed_params`]: the words of a formula that name a LET or LAMBDA
//! parameter and have no `_xlpm.` in front, which Excel saves them with
//! (`_xlop.` in place of the brackets of a LAMBDA's `[y]`).

use crate::{Call, Formula, Location, Name, Param, Span, Token, TokenKind};
use scan::{Found, Frame, Open, merged};
use std::collections::HashMap;

mod scan;

/// A parameter word to write with its prefix: the bytes `span` are written
/// as `prefix` and then the text of `name`. For a word (`x`) `span` and
/// `name` are the same and `prefix` is `_xlpm.`; for a parameter a LAMBDA
/// may leave out (`[y]`) `span` is the brackets and the name inside, and
/// `prefix` is `_xlop.`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnprefixedParam {
    /// The bytes to replace: a word, or a bracketed name.
    pub span: Span,
    /// The name to write after `prefix`: `span` itself for a word, the name
    /// inside the brackets for a bracketed one.
    pub name: Span,
    /// The prefix to write: `_xlpm.`, or `_xlop.` for a bracketed name.
    pub prefix: &'static str,
}

impl UnprefixedParam {
    /// A word to write `_xlpm.` before.
    fn word(span: Span) -> Self {
        Self {
            span,
            name: span,
            prefix: "_xlpm.",
        }
    }

    /// A bracketed `name` to write as `_xlop.` and the name, in place of
    /// `span`.
    fn optional(span: Span, name: Span) -> Self {
        Self {
            span,
            name,
            prefix: "_xlop.",
        }
    }
}

/// The words of `formula` to write a prefix before (or, for a LAMBDA's `[y]`,
/// to write `_xlop.` in place of the brackets), in ascending order of
/// the start of their span, each once: the words in a call of LET or LAMBDA
/// that name a parameter, and the words in its scope that name the same
/// parameter (each to be written with `_xlpm.`), and the arguments of a
/// LAMBDA that are a bracketed name (`[y]`, to be written `_xlop.y`). A word
/// that has `_xlpm.` or `_xlop.` already is not one.
///
/// The calls are the ones of `LET` and `LAMBDA` that are not passed as a
/// value and have no sheet or book in front, with no prefix or `_xlfn.`,
/// `_xlws.` or `_xlfn._xlws.` (letter case aside), whose name is followed by
/// `(` directly (Excel does not read a name, whitespace and `(` as a call,
/// so `LAMBDA (x,x)` defines nothing). Arguments are cut at the commas that
/// are directly in the call (not inside a `()` or `{}` of an argument), up to
/// the `)` that closes it, or the end of the formula when none does. A `}`
/// directly in the call closes nothing and is part of the argument.
///
/// - **A parameter**: an argument that is one word, which `Facts::names` has
///   as a name or `Facts::params` has as a `_xlpm.` or `_xlop.` word. In a
///   LAMBDA, every argument but the last. In a LET, the arguments at even
///   places (from 0) before the last; the arguments between are their
///   values.
/// - **A parameter that may be left out**: in a LAMBDA, an argument but the
///   last that is one bracket token (`[y]`) holding one name of word
///   characters, with no prefix, that is no cell and not `TRUE` or `FALSE`
///   (so not `[#This Row]`, `[A1]` or `[ y ]`). It defines the name `y` as a
///   word does, and is reported as the whole `[y]` with the name `y` inside
///   and the prefix `_xlop.`. In a LET, or as the last argument of a
///   LAMBDA, a bracket defines nothing.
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
pub fn unprefixed_params(formula: &Formula) -> Vec<UnprefixedParam> {
    let (names, params) = indexed(formula);
    let found = scan(formula, &names, &params);
    let facts = &formula.facts;
    let words = (names.values().map(|name| (name.name.as_str(), name.span))).chain(
        (facts.calls.iter())
            .filter(|call| !call.passed && call.prefix.is_empty())
            .filter(|call| call.location == Location::default())
            .map(|call| (call.name.as_str(), call.span)),
    );
    let scopes = merged(found.scopes);
    let mut spans = found.defined;
    spans.extend(words.filter_map(|(name, span)| {
        let scopes = scopes.get(name)?;
        // The last scope that starts at or before the word is the only one
        // that can hold it: the scopes are disjoint.
        let before = scopes.partition_point(|&(from, _)| from <= span.start);
        let (_, to) = scopes.get(before.checked_sub(1)?)?;
        (span.end <= *to).then_some(UnprefixedParam::word(span))
    }));
    spans.sort_by_key(|param| param.span.start);
    spans.dedup();
    spans
}

/// The required parameters of `formula` that come after a parameter that
/// may be left out in the same LAMBDA, in ascending order of the start of
/// their span. Excel for Mac refused `LAMBDA([x],y,x)(,1)`: a required
/// parameter may not follow an optional one.
///
/// The LAMBDA calls and their parameters are the ones `unprefixed_params`
/// reads: a call whose name is followed by `(` directly, with every argument
/// but the last a parameter. A parameter is **optional** when it is a
/// bracketed name (`[y]`) or a word with `_xlop.` (`_xlop.y`), and
/// **required** when it is a word naming a name (`y`) or a word with
/// `_xlpm.` (`_xlpm.y`). An argument that is neither (a number, say) is no
/// parameter and changes nothing. A LAMBDA nested in another is judged on
/// its own parameters. LET has no optional parameter and is not read.
///
/// Each is a [`Param`] with the name in upper case without its prefix and
/// the span of the word, prefix included.
#[must_use]
pub fn required_after_optional(formula: &Formula) -> Vec<Param> {
    let (names, params) = indexed(formula);
    let mut late = scan(formula, &names, &params).late;
    late.sort_by_key(|param| param.span.start);
    late
}

/// The words of `formula` that name a LET or LAMBDA parameter, by where each
/// starts: the names (`Facts::names`, with no sheet or book) and the
/// `_xlpm.` and `_xlop.` words (`Facts::params`).
fn indexed(formula: &Formula) -> (HashMap<usize, &Name>, HashMap<usize, &Param>) {
    let facts = &formula.facts;
    let names = (facts.names.iter())
        .filter(|name| name.location == Location::default())
        .map(|name| (name.span.start, name))
        .collect();
    let params = (facts.params.iter())
        .map(|param| (param.span.start, param))
        .collect();
    (names, params)
}

/// Reads the tokens of `formula` once and returns what its calls of LET and
/// LAMBDA define.
fn scan<'a>(
    formula: &'a Formula,
    names: &'a HashMap<usize, &'a Name>,
    params: &'a HashMap<usize, &'a Param>,
) -> Found<'a> {
    let binders: HashMap<usize, bool> = (formula.facts.calls.iter().filter(|call| binds(call)))
        .map(|call| (call.span.start, call.name == "LAMBDA"))
        .collect();
    let mut found = Found {
        text: &formula.text,
        names,
        params,
        scopes: HashMap::new(),
        defined: Vec::new(),
        late: Vec::new(),
    };
    let mut stack: Vec<Frame> = Vec::new();
    let mut previous: Option<Token> = None;
    let tokens = (formula.tokens.iter()).filter(|token| token.kind != TokenKind::Whitespace);
    for token in tokens {
        match token.kind {
            TokenKind::OpenParen | TokenKind::OpenBrace => {
                let call = previous.filter(|_| token.kind == TokenKind::OpenParen);
                let call = call.and_then(|word| {
                    // The `(` must follow the name directly.
                    let lambda = *binders.get(&word.span.start)?;
                    (word.span.end == token.span.start).then_some(())?;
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
    found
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
