//! `read --format text`: for a person at a terminal, and not a contract.
//!
//! Each row is a line on stdout: its number, then the value of each column
//! from A, separated by tabs. A string's or an error value's backslash,
//! tab, line feed and carriage return are written `\\`, `\t`, `\n` and
//! `\r`, so a value never splits its line or its column (the host's
//! `write_value` writes each value, with `Escape::Line`). A number is
//! written as Rust writes it, but in an exponent's form below 1e-5 and
//! from 1e16; a boolean `TRUE` or `FALSE`, as Excel shows one; a date or
//! time in ISO 8601 (`2024-01-31T08:30:00.000`), and elapsed time in hours
//! that do not wrap at a day (`26:03:00.000`). The problems found, and why
//! no sheet was read, go to stderr, a line each, after the rows.

use super::{End, Sink};
use crate::CliError;
use crate::text::problems;
use std::fmt::Write as _;
use std::io::Write;
use xlsx_graft_host::{Escape, write_value};
use xlsx_graft_read::Row;

/// Prints the rows to `out` and the problems to `err`.
pub(super) struct Text<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    /// The line being written, reused.
    line: String,
}

impl<'a> Text<'a> {
    pub(super) fn new(out: &'a mut dyn Write, err: &'a mut dyn Write) -> Self {
        Self {
            out,
            err,
            line: String::new(),
        }
    }
}

impl Sink for Text<'_> {
    fn row(&mut self, row: &Row) -> Result<(), CliError> {
        self.line.clear();
        // Writing to a String does not fail.
        let _ = write!(self.line, "{}", row.number());
        for value in row.values() {
            self.line.push('\t');
            let _ = write_value(&mut self.line, value, Escape::Line);
        }
        self.line.push('\n');
        self.out
            .write_all(self.line.as_bytes())
            .map_err(CliError::Write)
    }

    /// Writes the problems to `err` once the rows before them are out.
    fn end(&mut self, end: &End) -> Result<(), CliError> {
        self.out.flush().map_err(CliError::Write)?;
        let error = end.error.as_ref().map(|error| error as _);
        problems(self.err, &end.diagnostics, error);
        Ok(())
    }
}
