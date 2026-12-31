//! `ops`: workbooks written by write sessions of `xlsx-graft-host`, for Excel
//! to open (`make excel:check`). Each session is NDJSON in a file of
//! `src/ops/`, embedded in the binary and run by `write_path`.
//!
//! `ops/sessions.rs` lists the sessions and says what each writes.
//!
//! A session that does not end `ok` is `FixturesGenError::Ops`, whose message
//! holds the session's report as JSON.

mod sessions;
#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use crate::repack::{io_error, workbooks};
use sessions::{CREATED, OPENED, SINGLE};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_host::{Policy, WriteLimits, WriteRequest, write_path};
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_read::{ReadLimits, SheetKind, Workbook, WorkbookPart};

/// What stands for the name of the first worksheet of the workbook in a
/// session, written to sit inside a JSON string.
const SHEET: &str = "{{SHEET}}";

/// What stands for a string of 32,768 characters in a session, the most
/// UTF-16 code units plus one that a cell holds, so a cell of it is cut.
const LONG: &str = "{{LONG}}";

/// Runs `ops` for `args`, the two directories that follow it: the one the
/// workbooks to open are read from and the one the workbooks are written to,
/// which is created if it does not exist. Each workbook written is a line of
/// `out`.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [from, to] = args else {
        return Err(FixturesGenError::Usage);
    };
    let to = Path::new(to);
    fs::create_dir_all(to).map_err(io_error(to))?;
    for (name, ops) in CREATED {
        let target = to.join(name);
        session(ops, None, &target)?;
        writeln!(out, "{}", target.display()).map_err(FixturesGenError::Output)?;
    }
    for source in workbooks(Path::new(from))? {
        let stem = source.file_stem().unwrap_or_default().to_string_lossy();
        let ext = source.extension().unwrap_or_default().to_string_lossy();
        for (suffix, ops) in OPENED {
            let target = to.join(format!("{stem}-{suffix}.{ext}"));
            opened(ops, &source, &target)?;
            writeln!(out, "{}", target.display()).map_err(FixturesGenError::Output)?;
        }
    }
    for (from_name, to_name, ops) in SINGLE {
        let target = to.join(to_name);
        opened(ops, &Path::new(from).join(from_name), &target)?;
        writeln!(out, "{}", target.display()).map_err(FixturesGenError::Output)?;
    }
    Ok(())
}

/// Runs the session `ops` over the workbook at `source`, with the name of its
/// first worksheet where the session has `{{SHEET}}`, and writes the workbook
/// to `target`.
fn opened(ops: &str, source: &Path, target: &Path) -> Result<(), FixturesGenError> {
    let sheet = first_worksheet(source)
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    session(&ops.replace(SHEET, &sheet), Some(source), target)
}

/// The name of the first worksheet of the workbook at `source`, empty when
/// the workbook cannot be read or has none: the session that names it is then
/// refused, and its report says why.
fn first_worksheet(source: &Path) -> String {
    let find = || {
        let file = File::open(source).ok()?;
        let mut diagnostics = Diagnostics::new();
        let mut package = Package::open(file, &Limits::default(), &mut diagnostics).ok()??;
        let workbook = Workbook::find(&package, &mut diagnostics)?;
        let limits = ReadLimits::default();
        let read = WorkbookPart::read(&mut package, &workbook, &limits, &mut diagnostics);
        let book = read.ok()??;
        let sheets = book.sheets().iter();
        let mut worksheets = sheets.filter(|sheet| {
            sheet
                .part()
                .is_some_and(|part| part.kind() == SheetKind::Worksheet)
        });
        worksheets.next().map(|sheet| sheet.name().to_owned())
    };
    find().unwrap_or_default()
}

/// Runs the session `ops` over the workbook at `input` (none for a session
/// that creates one) and writes the workbook to `target`.
fn session(ops: &str, input: Option<&Path>, target: &Path) -> Result<(), FixturesGenError> {
    let ops = ops.replace(LONG, &"x".repeat(32_768));
    let mut reader = ops.as_bytes();
    // A fixed salt, so that a session writes the same workbook each time.
    let mut salt = || Ok([0; 16]);
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    let report = write_path(request, input, target);
    if report.ok {
        return Ok(());
    }
    Err(FixturesGenError::Ops {
        path: target.to_owned(),
        detail: report.to_json().unwrap_or_default(),
    })
}
