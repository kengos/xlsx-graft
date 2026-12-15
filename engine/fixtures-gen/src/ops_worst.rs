//! `ops-worst` and `write-ops`: the write session whose lines would take the
//! most memory for a parser that builds a `serde_json::Value` tree of a line
//! before it reads its `op`, and the program that runs a session
//! from a file, which `make bench:memory` measures for the peak memory of
//! reading a line.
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
//! then a `style` op and a `setDefinedName` op with a text of nearly 1 MiB,
//! and `save`.
//!
//! `write-ops <ops.ndjson> <out.xlsx>` runs the session in a file with the
//! host's `write_path` under a policy that is the default but for
//! `maxFormulaBytes`, raised to 1 MiB (the formula of the defined name is
//! nearly 1 MiB), the default limits and an all-zero salt, and writes the
//! workbook to `<out.xlsx>`, whose path is a line of the output. It fails when the session
//! does not end `ok`, so that a session the engine refuses is not measured as
//! if it ran.

#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::path::Path;
use xlsx_graft_host::{Input, Policy, WriteLimits, WriteRequest, write_path};

/// The number of sheets that are given rows, the most a session gives rows to.
const SHEETS: usize = 8;

/// The most bytes a line of the session has: a little less than the most a
/// line may take, `WriteLimits::DEFAULT_MAX_LINE_BYTES` (1 MiB).
const LINE_BYTES: usize = 1_040_000;

/// The characters of a string cell that is not cut.
const CELL_CHARS: usize = 32_767;

/// The number of the columns a sheet may declare.
const COLUMNS: usize = 16_384;

/// The `\uXXXX` escape of the letter `a`, which a character of a long string is
/// written as.
const ESCAPED_A: &str = "\\u0061";

/// Runs `ops-worst` for `args`, one directory, which is created if it does not
/// exist; the path of the file written is a line of `out`.
pub(crate) fn generate(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [dir] = args else {
        return Err(FixturesGenError::Usage);
    };
    let dir = Path::new(dir);
    fs::create_dir_all(dir).map_err(io(dir))?;
    let path = dir.join("ops-worst.ndjson");
    fs::write(&path, worst_session(SHEETS, 2)).map_err(io(&path))?;
    writeln!(out, "{}", path.display()).map_err(FixturesGenError::Output)
}

/// Runs `write-ops` for `args`: the session to run and the workbook to write.
pub(crate) fn write(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [ops, target] = args else {
        return Err(FixturesGenError::Usage);
    };
    let (ops, target) = (Path::new(ops), Path::new(target));
    let parent = target.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(parent).map_err(io(parent))?;
    let mut reader = BufReader::new(File::open(ops).map_err(io(ops))?);
    // A fixed salt, so that a session writes the same workbook each time.
    let mut salt = || Ok([0; 16]);
    // `Policy::read` accepts this constant; were it refused, the default policy
    // would apply and `write-ops` would fail on `formula_too_long`.
    let policy = Policy::read(Input::Bytes(br#"{"maxFormulaBytes":1048576}"#)).unwrap_or_default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    let report = write_path(request, None, target);
    if !report.ok {
        return Err(FixturesGenError::Ops {
            path: target.to_owned(),
            detail: report.to_json().unwrap_or_default(),
        });
    }
    writeln!(out, "{}", target.display()).map_err(FixturesGenError::Output)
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
