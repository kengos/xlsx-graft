//! `ops-worst`: the write session whose lines would take the most memory for
//! a parser that builds a `serde_json::Value` tree of a line before it reads
//! its `op`, and the policy that session needs, which `make bench:memory`
//! gives the CLI's `write` to measure the peak memory of reading a line.
//!
//! `ops-worst <dir>` writes `<dir>/ops-worst.ndjson` (`worst_session`): `create`,
//! `addSheet` for 8 sheets (the most a session gives rows to) and, on each
//! sheet, lines of nearly 1 MiB (the most a line may take) of these kinds:
//!
//! - rows with no cell, `{"cells":[]}`, as many as fit in a line (the line
//!   with the most values),
//! - rows of 16,384 tagged cells `{"number":0}` (the most cells a row has),
//! - rows of 16,384 cells that are the string `"a"` written as an escape
//!   (a copy of the text for each cell),
//! - a row of cells that are strings of 32,767 characters (the most a cell
//!   holds), each written as `\uXXXX` escapes (six bytes for a character),
//! - the declaration of 16,384 columns,
//!
//! and, on each sheet, 64 `dataValidation` ops, each with a prompt and an alert
//! of the most characters and a `custom` formula of about 8,000 characters:
//! 32 whose formula names no sheet and 32 whose formula names one, which are
//! written in the x14 extension, so each of the two lists of rules of each
//! sheet passes the 8 KiB past which it moves to the one temporary file the
//! lists share,
//!
//! then a `style` op and a `setDefinedName` op with a text of nearly 1 MiB,
//! and `save`.
//!
//! It also writes `<dir>/ops-worst-policy.json` (`POLICY`), the default policy
//! but for `maxFormulaBytes`, raised to 1 MiB (the formula of the defined name
//! is nearly 1 MiB), and prints the two paths, one path per line. Under the
//! default policy the session fails on `formula_too_long`, which is why it
//! needs this policy. The check of `cli_ops` in bench/ruby/plan.rb requires
//! the report's `ok` to be true, so a session the CLI refuses is a failed
//! run, not a measurement.

#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;

/// The number of sheets that are given rows, the most a session gives rows to.
const SHEETS: usize = 8;

/// The most bytes a line of the session has: a little less than the most a
/// line may take, `WriteLimits::DEFAULT_MAX_LINE_BYTES` (1 MiB).
const LINE_BYTES: usize = 1_040_000;

/// The policy the session needs: `maxFormulaBytes` raised to 1 MiB, the most a
/// line may take, for the formula of the defined name.
const POLICY: &str = "{\"maxFormulaBytes\":1048576}\n";

/// The characters of a string cell that is not cut.
const CELL_CHARS: usize = 32_767;

/// The number of the columns a sheet may declare.
const COLUMNS: usize = 16_384;

/// The `\uXXXX` escape of the letter `a`, which a character of a long string is
/// written as.
const ESCAPED_A: &str = "\\u0061";

/// The number of data validations of a sheet in each of its two lists.
const RULES: usize = 32;

/// Runs `ops-worst` for `args`, one directory, which is created if it does not
/// exist; the paths of the session's file and of the policy's are lines of
/// `out`.
pub(crate) fn generate(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [dir] = args else {
        return Err(FixturesGenError::Usage);
    };
    let dir = Path::new(dir);
    fs::create_dir_all(dir).map_err(io(dir))?;
    let path = dir.join("ops-worst.ndjson");
    fs::write(&path, worst_session(SHEETS, 2)).map_err(io(&path))?;
    let policy = dir.join("ops-worst-policy.json");
    fs::write(&policy, POLICY).map_err(io(&policy))?;
    writeln!(out, "{}\n{}", path.display(), policy.display()).map_err(FixturesGenError::Output)
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> FixturesGenError {
    let path = path.to_owned();
    move |source| FixturesGenError::Io { path, source }
}

/// The NDJSON of the session: `sheets` sheets, each given `rows_lines` lines of
/// rows with no cell and one of each other kind of line.
pub(crate) fn worst_session(sheets: usize, rows_lines: usize) -> String {
    let mut lines = vec![String::from(r#"{"op":"create"}"#)];
    for number in 1..=sheets {
        lines.push(format!(r#"{{"op":"addSheet","name":"S{number}"}}"#));
    }
    for number in 1..=sheets {
        let sheet = format!("S{number}");
        lines.push(columns_line(&sheet));
        lines.extend(std::iter::repeat_n(empty_rows_line(&sheet), rows_lines));
        lines.push(wide_rows_line(&sheet));
        lines.push(escaped_cells_line(&sheet));
        lines.push(long_strings_line(&sheet));
        lines.extend(validation_lines(&sheet));
    }
    lines.push(style_line());
    lines.push(defined_name_line());
    lines.push(String::from(r#"{"op":"save"}"#));
    lines.join("\n") + "\n"
}

/// A `rows` op of `sheet` whose `rows` are `row` written as many times as fit
/// in a line (`LINE_BYTES`), at most `most`.
fn rows_line(sheet: &str, row: &str, most: usize) -> String {
    let head = format!(r#"{{"op":"rows","sheet":"{sheet}","rows":["#);
    let count = ((LINE_BYTES - head.len()) / (row.len() + 1)).min(most);
    format!("{head}{}]}}", vec![row; count].join(","))
}

/// Rows with no cell, as many as fit in a line.
fn empty_rows_line(sheet: &str) -> String {
    rows_line(sheet, r#"{"cells":[]}"#, usize::MAX)
}

/// Rows of 16,384 tagged cells, as many as fit in a line.
fn wide_rows_line(sheet: &str) -> String {
    let cells = vec![r#"{"number":0}"#; COLUMNS].join(",");
    rows_line(sheet, &format!(r#"{{"cells":[{cells}]}}"#), usize::MAX)
}

/// Rows of 16,384 cells that are the string `"a"` written as an escape, which
/// is read as a copy of the text for each cell, as many rows as fit in a line.
fn escaped_cells_line(sheet: &str) -> String {
    let cell = format!(r#""{ESCAPED_A}""#);
    let cells = vec![cell; COLUMNS].join(",");
    rows_line(sheet, &format!(r#"{{"cells":[{cells}]}}"#), usize::MAX)
}

/// One row of strings of 32,767 characters, each written as escapes, as many
/// cells as fit in a line.
fn long_strings_line(sheet: &str) -> String {
    let text = format!(r#""{}""#, ESCAPED_A.repeat(CELL_CHARS));
    let head = format!(r#"{{"op":"rows","sheet":"{sheet}","rows":[{{"cells":["#);
    let count = (LINE_BYTES - head.len()) / (text.len() + 1);
    format!("{head}{}]}}]}}", vec![text; count].join(","))
}

/// The declaration of the most columns a sheet has, with no row: the columns
/// are read and no row opens the sheet.
fn columns_line(sheet: &str) -> String {
    let columns = vec![r#"{"type":"auto"}"#; COLUMNS].join(",");
    format!(r#"{{"op":"rows","sheet":"{sheet}","columns":[{columns}],"rows":[]}}"#)
}

/// The `dataValidation` ops of `sheet`: `RULES` rules of the cells of column
/// `A` whose formula names no sheet, and `RULES` of the cells of column `B`
/// whose formula names the sheet itself.
fn validation_lines(sheet: &str) -> Vec<String> {
    // About 8,000 characters, under the 8,192 Excel allows in a formula.
    let sum = "1+".repeat(4_000);
    let title = "t".repeat(32);
    let prompt = "p".repeat(255);
    let alert = "a".repeat(224);
    let line = |range: String, cell: String| {
        format!(
            r#"{{"op":"dataValidation","sheet":"{sheet}","range":"{range}","type":"custom","formula":"LEN({cell})<{sum}1","prompt":{{"title":"{title}","message":"{prompt}"}},"alert":{{"title":"{title}","message":"{alert}"}}}}"#
        )
    };
    let plain = (1..=RULES).map(|row| line(format!("A{row}"), format!("A{row}")));
    let extension = (1..=RULES).map(|row| line(format!("B{row}"), format!("'{sheet}'!B{row}")));
    plain.chain(extension).collect()
}

/// A `style` op that declares a number format of nearly the most a line holds.
fn style_line() -> String {
    let code = "0".repeat(LINE_BYTES - 100);
    format!(r#"{{"op":"style","name":"Big","numberFormat":"{code}"}}"#)
}

/// A `setDefinedName` op with a formula of nearly the most a line holds.
fn defined_name_line() -> String {
    let formula = "0".repeat(LINE_BYTES - 100);
    format!(r#"{{"op":"setDefinedName","name":"Big","formula":"{formula}"}}"#)
}
