//! `shared-ops`: writes the operations that write and edit the workbook
//! `shared-<n>` with the engine, as NDJSON files for the CLI's `write`
//! command, so that the benchmarks and `make bench:try` give the CLI the same
//! rows the Ruby and Python libraries write.
//!
//! `shared-ops <dir> shared-<n>` writes two files into `<dir>`, which is
//! created if it does not exist, and prints each path as a line, the write
//! session first:
//!
//! - `shared-<n>.ndjson` (`write_session`): `create`, `addSheet` of the sheet
//!   `Data` and, in `rows` ops, the header row and the `<n>` data rows of
//!   [`write_shared_book`](crate::write_shared_book) (the number `k`, then the
//!   two strings of `row_strings`, in data row `k`), then `save`. The columns
//!   are not declared (each value is read as what it is: a string or a
//!   number) and no row gives its `row` (each follows the one before). The
//!   rows are split over as many `rows` ops as it takes for no line to be
//!   longer than the host reads, `WriteLimits::DEFAULT_MAX_LINE_BYTES`.
//! - `shared-<n>-edit.ndjson` (`edit_session`): `open`, a `cell` op that writes
//!   the number -1 in column A of the sheet's row `<n> / 2 + 1` (integer
//!   division; `A50001` for 100,000 rows), and `save`. The rows hold 1 to
//!   `<n>`, so -1 is a value no row had when `<n>` is at least 2; with 1 the
//!   edited row is the header row.
//!
//! The write session of 1,000,000 rows is about 120 MB, so it is written to
//! the file a line at a time, not built in memory.

#[cfg(test)]
mod tests;

use crate::shared::{SHARED_HEADER, row_strings};
use crate::{BookSpec, FixturesGenError, Kind};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use xlsx_graft_host::WriteLimits;

/// The number written over the value of the edited cell.
const EDIT_VALUE: i64 = -1;

/// The start of a `rows` line, up to the first row.
const ROWS_HEAD: &str = r#"{"op":"rows","sheet":"Data","rows":["#;

/// The end of a `rows` line, after the last row.
const ROWS_TAIL: &str = "]}";

/// Runs `shared-ops` for `args`: a directory and a book `shared-<n>`; the
/// paths of the two files written are lines of `out`.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [dir, book] = args else {
        return Err(FixturesGenError::Usage);
    };
    let rows = match BookSpec::parse(book) {
        Ok(spec) if spec.kind == Kind::Shared => spec.rows,
        _ => {
            let given = book.to_string_lossy().into_owned();
            return Err(FixturesGenError::SharedOpsBook(given));
        }
    };
    let dir = Path::new(dir);
    fs::create_dir_all(dir).map_err(|source| FixturesGenError::Io {
        path: dir.to_owned(),
        source,
    })?;
    let max_line = max_line();
    let write = dir.join(format!("shared-{rows}.ndjson"));
    write_file(&write, |file| write_session(file, rows, max_line))?;
    let edit = dir.join(format!("shared-{rows}-edit.ndjson"));
    write_file(&edit, |file| file.write_all(edit_session(rows).as_bytes()))?;
    for path in [write, edit] {
        writeln!(out, "{}", path.display()).map_err(FixturesGenError::Output)?;
    }
    Ok(())
}

/// The most bytes a line of the write session has, its newline not counted:
/// one less than `WriteLimits::DEFAULT_MAX_LINE_BYTES`, the most the host reads
/// in a line. The host does not count the line break in that limit
/// (engine/host/src/write.rs); the one byte less is a margin.
fn max_line() -> usize {
    let most = usize::try_from(WriteLimits::DEFAULT_MAX_LINE_BYTES).unwrap_or(usize::MAX);
    most.saturating_sub(1)
}

/// Writes `path` with `fill`, to `<path>.part` first and renamed once it is
/// written, so that a write that fails before the end leaves the file at `path`
/// as it was.
fn write_file(
    path: &Path,
    fill: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> Result<(), FixturesGenError> {
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| FixturesGenError::Io { path, source }
    };
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = Path::new(&part);
    let mut file = BufWriter::new(File::create(part).map_err(io(part))?);
    fill(&mut file)
        .and_then(|()| file.flush())
        .map_err(io(part))?;
    fs::rename(part, path).map_err(io(path))
}

/// Writes the write session of `rows` data rows to `w`, with no line longer
/// than `max_line` bytes (its newline not counted). A `rows` line takes rows
/// until the next would pass `max_line`, and a row that alone passes it is
/// the only row of its line.
fn write_session(w: &mut dyn Write, rows: u32, max_line: usize) -> io::Result<()> {
    writeln!(w, r#"{{"op":"create"}}"#)?;
    writeln!(w, r#"{{"op":"addSheet","name":"Data"}}"#)?;
    let mut line = String::from(ROWS_HEAD);
    let mut in_line = 0;
    let header = format!(
        r#"{{"cells":[{}]}}"#,
        SHARED_HEADER.map(|title| format!("\"{title}\"")).join(",")
    );
    for row in std::iter::once(header).chain((1..=rows).map(row_json)) {
        if in_line > 0 && line.len() + 1 + row.len() + ROWS_TAIL.len() > max_line {
            writeln!(w, "{line}{ROWS_TAIL}")?;
            line.clear();
            line.push_str(ROWS_HEAD);
            in_line = 0;
        }
        if in_line > 0 {
            line.push(',');
        }
        line.push_str(&row);
        in_line += 1;
    }
    writeln!(w, "{line}{ROWS_TAIL}")?;
    writeln!(w, r#"{{"op":"save"}}"#)
}

/// The data row `row` as a `rows` op's row: the number and the two strings,
/// which hold only characters JSON writes as they are.
fn row_json(row: u32) -> String {
    let [first, second] = row_strings(row);
    format!(r#"{{"cells":[{row},"{first}","{second}"]}}"#)
}

/// The edit session of a workbook of `rows` data rows, as the text of its
/// three lines. `rows` is at least 2: with 1 the sheet's row `1 / 2 + 1`, the
/// edited one, is the header row.
fn edit_session(rows: u32) -> String {
    format!(
        concat!(
            "{{\"op\":\"open\"}}\n",
            "{{\"op\":\"cell\",\"sheet\":\"Data\",\"at\":\"A{}\",\"number\":{}}}\n",
            "{{\"op\":\"save\"}}\n",
        ),
        rows / 2 + 1,
        EDIT_VALUE
    )
}
