//! [`Splice`]: a formula's text with spans of it replaced.

use crate::Span;

/// The text of a formula with replacements for some of its spans.
///
/// A replacement whose span starts inside the span of the last replacement
/// made (it starts inside a span already replaced) is skipped.
/// [`Splice::finish`] returns the text with each replacement made and the
/// rest as it was.
///
/// `Splice` expects each span to be a byte range of the text on character
/// boundaries with `start <= end` (as the spans of `analyze` are), given in
/// ascending order of `start` (sort them first). For any other span the text
/// `Splice::finish` returns is not specified, and `Splice` never panics.
#[derive(Debug, Clone)]
pub struct Splice<'a> {
    text: &'a str,
    out: String,
    /// The byte of `text` the next piece taken from it starts at.
    at: usize,
}

impl<'a> Splice<'a> {
    /// A splice of `text` with nothing replaced.
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            out: String::new(),
            at: 0,
        }
    }

    /// Whether `span` starts inside the span of the last replacement made,
    /// so that [`Splice::replace`] skips it.
    #[must_use]
    pub fn covers(&self, span: Span) -> bool {
        span.start < self.at
    }

    /// Replaces `span` with `with` and returns `true`, or returns `false`
    /// and changes nothing when [`Splice::covers`] is `true` for `span`. A
    /// span with `start == end` inserts `with` at that byte.
    pub fn replace(&mut self, span: Span, with: &str) -> bool {
        if self.covers(span) {
            return false;
        }
        self.out
            .push_str(self.text.get(self.at..span.start).unwrap_or_default());
        self.out.push_str(with);
        self.at = span.end;
        true
    }

    /// The text with the replacements made: what `replace` wrote, then the
    /// rest of the text after the last replaced span.
    #[must_use]
    pub fn finish(mut self) -> String {
        self.out
            .push_str(self.text.get(self.at..).unwrap_or_default());
        self.out
    }
}

#[cfg(test)]
mod tests;
