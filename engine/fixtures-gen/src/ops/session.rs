//! Runs one write session of `ops`: [`session`] over a workbook or none,
//! and [`opened`] over a workbook, with the name of its first worksheet
//! ([`first_worksheet`]) in place of `{{SHEET}}`.

use crate::FixturesGenError;
use std::fs::File;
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

/// Runs the session `ops` over the workbook at `source`, with the name of its
/// first worksheet where the session has `{{SHEET}}`, and writes the workbook
/// to `target`.
pub(super) fn opened(ops: &str, source: &Path, target: &Path) -> Result<(), FixturesGenError> {
    let sheet = first_worksheet(source)
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    session(&ops.replace(SHEET, &sheet), Some(source), target)
}

/// The name of the first worksheet of the workbook at `source`, empty when
/// the workbook cannot be read or has none: the session that names it is then
/// refused, and its report says why.
pub(super) fn first_worksheet(source: &Path) -> String {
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
pub(super) fn session(
    ops: &str,
    input: Option<&Path>,
    target: &Path,
) -> Result<(), FixturesGenError> {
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
