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
//! then a `style` op and a `setDefinedName` op with a text of nearly 1 MiB,
//! and `save`.
//!
//! It also writes `<dir>/ops-worst-policy.json` (`POLICY`), the default policy
//! but for `maxFormulaBytes`, raised to 1 MiB (the formula of the defined name
//! is nearly 1 MiB), and `<dir>/links-worst.ndjson` (`links_session`), the
//! session that holds the most until it saves: one sheet with 65,530
//! `hyperlink` ops (the most links a session adds) to URLs that take nearly the
//! 15 MiB the links and notes of a session take in all, and
//! `<dir>/notes-worst.ndjson` (`notes_session`): one sheet with 65,536 `note` ops
//! (the most notes a session adds), each with an author of its own, that take the
//! 15 MiB. It prints the four paths, one path per line. Under the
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

/// The most links a session adds.
const LINKS: usize = 65_530;

/// The bytes of the URL of each link: 240 bytes with the 160 each link counts
/// besides its texts, and [`LINKS`] times 240 is just below the 15,728,640 bytes
/// the links and notes of a session take at most.
const LINK_URL_BYTES: usize = 80;

/// The most notes a session adds.
const NOTES: usize = 65_536;

/// The bytes of the text of each note, and of its author: with the 160 each note
/// counts besides them, [`NOTES`] notes take 15,728,640 bytes.
const NOTE_TEXT_BYTES: usize = 40;

/// Runs `ops-worst` for `args`, one directory, which is created if it does not
/// exist; the paths of the session's file, of the policy's and of those of the
/// sessions of links and of notes are lines of `out`.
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
    let links = dir.join("links-worst.ndjson");
    fs::write(&links, links_session()).map_err(io(&links))?;
    let notes = dir.join("notes-worst.ndjson");
    fs::write(&notes, notes_session()).map_err(io(&notes))?;
    let paths = [path, policy, links, notes].map(|path| path.display().to_string());
    writeln!(out, "{}", paths.join("\n")).map_err(FixturesGenError::Output)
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

/// The NDJSON of the session of the most links.
fn links_session() -> String {
    one_sheet("Links", (1..=LINKS).map(link_line))
}

/// The NDJSON of the session of the most notes.
fn notes_session() -> String {
    one_sheet("Notes", (1..=NOTES).map(note_line))
}

/// The NDJSON of a session that adds the sheet `name`, runs `ops` and saves.
fn one_sheet(name: &str, ops: impl Iterator<Item = String>) -> String {
    let mut lines = vec![
        String::from(r#"{"op":"create"}"#),
        format!(r#"{{"op":"addSheet","name":"{name}"}}"#),
    ];
    lines.extend(ops);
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

/// A `hyperlink` op on the cell in column A of the row `row`, to a URL of
/// [`LINK_URL_BYTES`] that no other row has.
fn link_line(row: usize) -> String {
    let head = "https://example.com/";
    let url = format!("{head}{row:0>width$}", width = LINK_URL_BYTES - head.len());
    format!(r#"{{"op":"hyperlink","sheet":"Links","range":"A{row}","url":"{url}"}}"#)
}

/// A `note` op on the cell in column A of the row `row`, whose text and whose
/// author, of [`NOTE_TEXT_BYTES`] each, no other row has.
fn note_line(row: usize) -> String {
    let text = format!("{row:0>NOTE_TEXT_BYTES$}");
    format!(r#"{{"op":"note","sheet":"Notes","at":"A{row}","text":"{text}","author":"{text}"}}"#)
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
