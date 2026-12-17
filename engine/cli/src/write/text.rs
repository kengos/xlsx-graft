//! [`WriteText`]: the text form of a write session's result.
//!
//! The diagnostics under their headings as `verify` prints them, what the
//! input had too under `carried from the input`, why the engine could not
//! write when it could not, then the path written (escaped to stay on its
//! line, as a sheet name is) and a line for each sheet, and a last line of
//! the counts and whether the result is `ok`.

use std::fmt;
use std::path::Path;
use xlsx_graft_host::{
    DiagnosticsText, Escape, FailOn, RowsOp, SheetEntry, WriteReport, write_escaped,
};

/// A [`WriteReport`] as the text a person reads, and the path the workbook
/// is written to when the result is `ok`.
///
/// ```text
/// carried from the input
/// error
///   part_denied /xl/vbaProject.bin — the part ... holds macro content ...
///     fix (rules): add macro to parts.allow
/// wrote out.xlsx
///   Ledger (appendRows): rows 341 to 345
///   Notes
/// 0 errors, 0 warnings, 0 notices; carried: 1 error, 0 warnings, 0 notices — ok
/// ```
pub(super) struct WriteText<'a> {
    pub(super) report: &'a WriteReport,
    /// The path the workbook is written to.
    pub(super) output: &'a Path,
}

impl fmt::Display for WriteText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.report;
        write!(f, "{}", DiagnosticsText(&report.diagnostics))?;
        if !report.carried_diagnostics.is_empty() {
            writeln!(f, "carried from the input")?;
            write!(f, "{}", DiagnosticsText(&report.carried_diagnostics))?;
        }
        if let Some(error) = &report.error {
            writeln!(f, "could not write: {}", error.message)?;
        }
        if report.ok {
            write!(f, "wrote ")?;
            write_escaped(f, &self.output.to_string_lossy(), Escape::Line)?;
            writeln!(f)?;
            for sheet in &report.sheets {
                sheet_line(f, sheet)?;
            }
        }
        verdict(f, report)
    }
}

/// A sheet's line: its name, `(added)` or the op that wrote rows to it, and
/// the rows written. The name is escaped as the text of the `sheets`
/// command escapes it.
fn sheet_line(f: &mut fmt::Formatter<'_>, sheet: &SheetEntry) -> fmt::Result {
    write!(f, "  ")?;
    write_escaped(f, &sheet.name, Escape::Line)?;
    if sheet.added {
        write!(f, " (added)")?;
    }
    match sheet.rows_op {
        Some(RowsOp::AppendRows) => write!(f, " (appendRows)")?,
        Some(RowsOp::ReplaceRows) => write!(f, " (replaceRows)")?,
        None => {}
    }
    if let (Some(first), Some(last)) = (sheet.first_row, sheet.last_row) {
        write!(f, ": rows {first} to {last}")?;
    }
    writeln!(f)
}

/// The last line: the counts, the counts of what the input had when it had
/// any, whether the result is `ok`, and a strict `failOn`.
fn verdict(f: &mut fmt::Formatter<'_>, report: &WriteReport) -> fmt::Result {
    write!(f, "{}", report.counts)?;
    if report.carried_counts != Default::default() {
        write!(f, "; carried: {}", report.carried_counts)?;
    }
    write!(f, " — {}", if report.ok { "ok" } else { "not ok" })?;
    if report.fail_on == FailOn::Warn {
        write!(f, " (failOn: warn)")?;
    }
    writeln!(f)
}

#[cfg(test)]
mod tests;
