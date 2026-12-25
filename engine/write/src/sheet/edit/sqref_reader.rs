//! [`SqrefReader`]: the text of an `sqref`, taken in the pieces the XML reader
//! gives it in, made into the ranges of one rule.

use crate::sheet::CellRange;
use crate::sheet::rule_ranges::RuleRanges;

/// The most bytes read of one range; a longer one makes the rule unreadable.
/// `XFD1048576:XFD1048576` has 21.
const TOKEN_BYTES: usize = 32;

/// The part of a range read so far, and whether the rule's ranges could all
/// be read. A comment, a CDATA section or a reference splits the text into
/// pieces.
#[derive(Debug)]
pub(super) struct SqrefReader {
    token: String,
    readable: bool,
}

impl Default for SqrefReader {
    fn default() -> Self {
        Self {
            token: String::new(),
            readable: true,
        }
    }
}

impl SqrefReader {
    /// Reads a piece of an `sqref`: each range ended by XML white space goes
    /// into `into`.
    pub(super) fn text(&mut self, text: &str, into: &mut RuleRanges) {
        for character in text.chars() {
            if matches!(character, ' ' | '\t' | '\n' | '\r') {
                self.end_range(into);
            } else if self.token.len() < TOKEN_BYTES {
                self.token.push(character);
            } else {
                self.readable = false;
            }
        }
    }

    /// Ends the range read so far, when there is one.
    pub(super) fn end_range(&mut self, into: &mut RuleRanges) {
        if !self.token.is_empty() {
            match CellRange::parse(&self.token) {
                Ok(range) => into.add_range(range),
                Err(_) => self.readable = false,
            }
            self.token.clear();
        }
    }

    /// Ends the rule, and starts over for the next.
    pub(super) fn finish(&mut self, into: &mut RuleRanges) {
        self.end_range(into);
        into.end_rule(self.readable);
        self.readable = true;
    }
}
