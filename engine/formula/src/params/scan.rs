//! The scan state of `unprefixed_params`: the calls of LET and LAMBDA still
//! open, their arguments so far, and the names and scopes they define.

use crate::{Name, Param, Span, Token};
use std::collections::HashMap;

/// `scopes` of each name sorted by start, with the ones that overlap or
/// touch made one, so that each name's list is disjoint.
pub(super) fn merged(
    scopes: HashMap<&str, Vec<(usize, usize)>>,
) -> HashMap<&str, Vec<(usize, usize)>> {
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
pub(super) enum Frame {
    /// One that is not the `(` of a call of LET or LAMBDA.
    Plain,
    /// The `(` of a call of LET or LAMBDA.
    Call(Open),
}

/// A call of LET or LAMBDA not yet closed: its arguments so far, and the
/// one being read.
pub(super) struct Open {
    lambda: bool,
    rest: Vec<Arg>,
    /// Where the argument being read starts.
    start: usize,
    /// How many tokens the argument being read has: each token read counts
    /// 1, and a `(` or `{` opened in the argument counts 2, so that what is
    /// inside it makes the argument more than one token.
    pub(super) count: usize,
    /// The last token read of the argument being read.
    only: Option<Token>,
}

impl Open {
    /// A call with no argument read, whose name ends at `name_end`.
    pub(super) fn new(lambda: bool, name_end: usize) -> Self {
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
    pub(super) fn add(&mut self, token: Token) {
        self.count = self.count.saturating_add(1);
        self.only = Some(token);
    }

    /// The `,` `comma` ends the argument being read.
    pub(super) fn split(&mut self, comma: Token) {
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
pub(super) struct Found<'a> {
    pub(super) names: &'a HashMap<usize, &'a Name>,
    pub(super) params: &'a HashMap<usize, &'a Param>,
    pub(super) scopes: HashMap<&'a str, Vec<(usize, usize)>>,
    pub(super) spans: Vec<Span>,
}

impl<'a> Found<'a> {
    /// Adds what the call `open`, closed at byte `end`, defines.
    pub(super) fn close(&mut self, open: Open, end: usize) {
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
