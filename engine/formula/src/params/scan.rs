//! The scan state of `unprefixed_params` and `required_after_optional`: the
//! calls of LET and LAMBDA still open, their arguments so far, the names and
//! scopes they define, and the required LAMBDA parameters that come after an
//! optional one.

use super::UnprefixedParam;
use crate::facts::word::{is_cell, split_prefix};
use crate::token::{is_word_char, is_word_start};
use crate::{Name, Param, Span, Token, TokenKind};
use std::collections::HashMap;

/// `scopes` of each name sorted by start, with the ones that overlap or
/// touch made one, so that each name's list is disjoint.
pub(super) fn merged(
    scopes: HashMap<String, Vec<(usize, usize)>>,
) -> HashMap<String, Vec<(usize, usize)>> {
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

/// The prefix of a LAMBDA parameter that may be left out.
const OPTIONAL_PREFIX: &str = "_xlop.";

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

/// The span of the one plain name inside `bracket`, a token of `text` that
/// is `[`, a name and `]` (`y` of `[y]`): a name of word characters, with no
/// prefix, that is no cell and not `TRUE` or `FALSE`. A LAMBDA argument that
/// is one such bracket defines a parameter that may be left out.
fn optional_name(text: &str, bracket: Token) -> Option<Span> {
    let inner = (text.get(bracket.span.start..bracket.span.end))
        .and_then(|written| written.strip_prefix('[')?.strip_suffix(']'))?;
    let mut chars = inner.chars();
    let word = chars.next().is_some_and(is_word_start) && chars.all(is_word_char);
    let plain = split_prefix(inner).0.is_empty()
        && !is_cell(inner)
        && !inner.eq_ignore_ascii_case("TRUE")
        && !inner.eq_ignore_ascii_case("FALSE");
    (bracket.kind == TokenKind::Bracket && word && plain).then_some(Span {
        start: bracket.span.start.saturating_add(1),
        end: bracket.span.end.saturating_sub(1),
    })
}

/// What the calls of LET and LAMBDA found, each handled when its `)` or the
/// end of the formula closes it: the names they define as parameters to
/// write, and the scope of each name.
pub(super) struct Found<'a> {
    pub(super) text: &'a str,
    pub(super) names: &'a HashMap<usize, &'a Name>,
    pub(super) params: &'a HashMap<usize, &'a Param>,
    pub(super) scopes: HashMap<String, Vec<(usize, usize)>>,
    pub(super) defined: Vec<UnprefixedParam>,
    /// The required parameters of a LAMBDA that come after an optional one.
    pub(super) late: Vec<Param>,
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
        let mut after_optional = false;
        let defined = (open.rest.iter().enumerate().step_by(step))
            .filter_map(|(at, arg)| Some((at, arg.word?)));
        for (at, token) in defined {
            let first = if open.lambda {
                &last
            } else {
                open.rest.get(at.saturating_add(2)).unwrap_or(&last)
            };
            let start = token.span.start;
            let bound = (self.names.get(&start))
                .map(|name| {
                    (
                        name.name.clone(),
                        Some(UnprefixedParam::word(name.span)),
                        false,
                    )
                })
                .or_else(|| {
                    let param = self.params.get(&start)?;
                    let written = self.text.get(param.span.start..param.span.end)?;
                    let optional = written
                        .get(..OPTIONAL_PREFIX.len())
                        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(OPTIONAL_PREFIX));
                    Some((param.name.clone(), None, optional))
                })
                .or_else(|| {
                    let name = optional_name(self.text, token).filter(|_| open.lambda)?;
                    let upper = self.text.get(name.start..name.end)?.to_ascii_uppercase();
                    let param = UnprefixedParam::optional(token.span, name);
                    Some((upper, Some(param), true))
                });
            if let Some((name, param, optional)) = bound {
                if open.lambda && optional {
                    after_optional = true;
                } else if open.lambda && after_optional {
                    self.late.push(Param {
                        name: name.clone(),
                        span: token.span,
                    });
                }
                self.scopes
                    .entry(name)
                    .or_default()
                    .push((first.start, last.end));
                self.defined.extend(param);
            }
        }
    }
}
