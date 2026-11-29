//! [`unprefixed_params`]: the words of a formula that name a LET or LAMBDA
//! parameter and have no `_xlpm.` in front, which Excel saves them with.

use crate::{Call, Formula, Location, Name, Param, Span, Token, TokenKind};
use std::collections::HashMap;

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

/// `scopes` of each name sorted by start, with the ones that overlap or
/// touch made one, so that each name's list is disjoint.
fn merged(scopes: HashMap<&str, Vec<(usize, usize)>>) -> HashMap<&str, Vec<(usize, usize)>> {
    let mut merged = HashMap::new();
    for (name, mut list) in scopes {
        list.sort_unstable();
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (from, to) in list {
            match out.last_mut() {
                Some((_, last_to)) if from <= *last_to => *last_to = (*last_to).max(to),
                _ => out.push((from, to)),
            }
        }
        merged.insert(name, out);
    }
    merged
}

/// One argument of a call: the bytes it covers, and its only token when it
/// has just one (a word, a number, a string, ...).
struct Arg {
    start: usize,
    end: usize,
    word: Option<Token>,
}

/// A `(` or `{` not yet closed.
enum Frame {
    /// One that is not the `(` of a call of LET or LAMBDA.
    Plain,
    /// The `(` of a call of LET or LAMBDA.
    Call(Open),
}

/// A call of LET or LAMBDA not yet closed: its arguments so far, and the
/// one being read.
struct Open {
    lambda: bool,
    rest: Vec<Arg>,
    /// Where the argument being read starts.
    start: usize,
    /// How many tokens the argument being read has: each token read counts
    /// 1, and a `(` or `{` opened in the argument counts 2, so that what is
    /// inside it makes the argument more than one token.
    count: usize,
    /// The last token read of the argument being read.
    only: Option<Token>,
}

impl Open {
    /// A call with no argument read, whose name ends at `name_end`.
    fn new(lambda: bool, name_end: usize) -> Self {
        Self {
            lambda,
            rest: Vec::new(),
            start: name_end,
            count: 0,
            only: None,
        }
    }

    /// The only token of the argument being read, if it has just one.
    fn word(&self) -> Option<Token> {
        self.only.filter(|_| self.count == 1)
    }

    /// `token` is a token of the argument being read.
    fn add(&mut self, token: Token) {
        self.count = self.count.saturating_add(1);
        self.only = Some(token);
    }

    /// The `,` `comma` ends the argument being read.
    fn split(&mut self, comma: Token) {
        let arg = Arg {
            start: self.start,
            end: comma.span.start,
            word: self.word(),
        };
        self.rest.push(arg);
        (self.start, self.count, self.only) = (comma.span.end, 0, None);
    }
}

/// What the calls of LET and LAMBDA found, each handled when its `)` or the
/// end of the formula closes it: the spans of the names they define, and the
/// scope of each name.
struct Found<'a> {
    names: &'a HashMap<usize, &'a Name>,
    params: &'a HashMap<usize, &'a Param>,
    scopes: HashMap<&'a str, Vec<(usize, usize)>>,
    spans: Vec<Span>,
}

impl<'a> Found<'a> {
    /// Adds what the call `open`, closed at byte `end`, defines.
    fn close(&mut self, open: Open, end: usize) {
        let last = Arg {
            start: open.start,
            end,
            word: open.word(),
        };
        let step = if open.lambda { 1 } else { 2 };
        let defined = (open.rest.iter().enumerate().step_by(step))
            .filter_map(|(at, arg)| Some((at, arg.word?.span.start)));
        for (at, start) in defined {
            let first = if open.lambda {
                &last
            } else {
                open.rest.get(at.saturating_add(2)).unwrap_or(&last)
            };
            let bound = (self.names.get(&start))
                .map(|name| (name.name.as_str(), Some(name.span)))
                .or_else(|| (self.params.get(&start)).map(|param| (param.name.as_str(), None)));
            if let Some((name, span)) = bound {
                self.scopes
                    .entry(name)
                    .or_default()
                    .push((first.start, last.end));
                self.spans.extend(span);
            }
        }
    }
}

#[cfg(test)]
mod tests;
