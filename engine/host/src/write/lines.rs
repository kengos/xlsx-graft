//! [`Lines`]: the ops of a session, read one line at a time under a bound
//! on the length of a line.

use std::io::{self, BufRead, Read};

/// Why the next line could not be read.
#[derive(Debug)]
pub(super) enum LineFault {
    /// The line `number` is longer than the `max` bytes (its line break
    /// not counted) a line may take; the rest of it is not read.
    TooLong {
        /// The line's number, counted from 1.
        number: u64,
        /// The most bytes a line may take.
        max: u64,
    },
    /// The reader failed.
    Io(io::Error),
}

/// A line that holds something: its number and its bytes, without the line
/// break.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Line {
    /// The line's number, counted from 1; the lines of only white space
    /// before it count too.
    pub(super) number: u64,
    /// The bytes of the line, without `\n` or `\r\n`.
    pub(super) bytes: Vec<u8>,
}

/// Reads the lines of a reader, at most `max` bytes each.
pub(super) struct Lines<'r> {
    reader: &'r mut dyn BufRead,
    max: u64,
    number: u64,
}

impl<'r> Lines<'r> {
    /// The lines `reader` holds, none longer than `max` bytes.
    pub(super) fn new(reader: &'r mut dyn BufRead, max: u64) -> Self {
        Self {
            reader,
            max,
            number: 0,
        }
    }

    /// The next line that holds something, or `None` at the end. A line of
    /// only ASCII white space is skipped, and still counts in the numbers.
    /// The white space is that of `u8::is_ascii_whitespace`: space, tab, line
    /// feed, form feed and carriage return. A vertical tab (0x0B) is not
    /// white space, so a line of it is an op that is not JSON.
    ///
    /// At most `max + 2` bytes of a line are read (its line break may be
    /// `\r\n`), so a line of any length takes no more memory than that.
    pub(super) fn next(&mut self) -> Result<Option<Line>, LineFault> {
        loop {
            let mut bytes = Vec::new();
            let read = (&mut *self.reader)
                .take(self.max.saturating_add(2))
                .read_until(b'\n', &mut bytes)
                .map_err(LineFault::Io)?;
            if read == 0 {
                return Ok(None);
            }
            self.number += 1;
            if bytes.last() == Some(&b'\n') {
                bytes.pop();
                if bytes.last() == Some(&b'\r') {
                    bytes.pop();
                }
            }
            if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > self.max {
                return Err(LineFault::TooLong {
                    number: self.number,
                    max: self.max,
                });
            }
            if !bytes.iter().all(u8::is_ascii_whitespace) {
                return Ok(Some(Line {
                    number: self.number,
                    bytes,
                }));
            }
        }
    }

    /// The number of the last line read, 0 before the first.
    pub(super) fn last(&self) -> u64 {
        self.number
    }
}

#[cfg(test)]
mod tests;
