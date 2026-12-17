//! [`WriteText`]: the text form of a write session's result.
//!
//! `WriteText` is a placeholder: one line, `ok` or `not ok`. A later change
//! replaces it with the form `verify` prints (the diagnostics under their
//! headings and the counts) and the path written and the sheets.

use std::fmt;
use std::path::Path;
use xlsx_graft_host::WriteReport;

/// A [`WriteReport`] as the text a person reads.
pub(super) struct WriteText<'a> {
    pub(super) report: &'a WriteReport,
    /// The path the workbook is written to.
    #[allow(dead_code, reason = "the text names the path from the next change")]
    pub(super) output: &'a Path,
}

impl fmt::Display for WriteText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", if self.report.ok { "ok" } else { "not ok" })
    }
}

#[cfg(test)]
mod tests;
