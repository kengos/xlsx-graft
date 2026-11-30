//! `ops`: workbooks written by write sessions of `xlsx-graft-host`, for Excel
//! to open (`make excel:check`). Each session is NDJSON in a file of
//! `src/ops/`, embedded in the binary and run by `write_path`.
//!
//! - `ops-create.xlsx` (`ops-create.ndjson`): `create`, `addSheet` (`Sheet1`) and
//!   `save` with the dates created 2026-01-01T00:00:00Z and modified 2026-11-30T12:00:00Z:
//!   a workbook of one empty sheet `Sheet1`, which replaces the built-in
//!   sheet (its part is `xl/worksheets/sheet2.xml`), with a
//!   `docProps/core.xml`.
//! - `ops-create-font.xlsx` (`ops-create-font.ndjson`): the same with the font
//!   Yu Gothic 11 and the row height 20 as the defaults.
//! - `ops-sheets.xlsx` (`ops-sheets.ndjson`): `create` and the sheet ops
//!   (`addSheet` three times, one at position 1, `renameSheet`, `moveSheet`,
//!   `setSheetState` to hidden, `activateSheet`, `setDefinedName` for the
//!   workbook and for a sheet, `removeDefinedName`), a `style` declaration
//!   that changes nothing in the workbook, and `save` with the dates: the
//!   sheets `Hidden` (hidden), `Summary` and `Values`, and the defined name
//!   `Total`.
//! - `<stem>-opened.<ext>` (`ops-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open` and `save` with the modified date
//!   2026-11-30T12:00:00Z, so the workbook is copied with only its modified
//!   date written anew (or its core properties added, when it has none).
//! - `<stem>-sheets.<ext>` (`ops-sheets-opened.ndjson`) for each workbook of
//!   the fixtures folder: `open`, `addSheet` of `Added` at position 1,
//!   `setDefinedName` of `AddedCell`, `activateSheet` of `Added` and `save`
//!   with the modified date.
//!
//! A session that does not end `ok` is `FixturesGenError::Ops`, whose message
//! holds the session's report as JSON.

#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use crate::repack::{io_error, workbooks};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;
use xlsx_graft_host::{Policy, WriteLimits, WriteRequest, write_path};

/// The workbooks made by `create`, and the session each is written by.
const CREATED: [(&str, &str); 3] = [
    ("ops-create.xlsx", include_str!("ops/ops-create.ndjson")),
    (
        "ops-create-font.xlsx",
        include_str!("ops/ops-create-font.ndjson"),
    ),
    ("ops-sheets.xlsx", include_str!("ops/ops-sheets.ndjson")),
];

/// The sessions that open a workbook, and the suffix of the name each writes
/// it under: one that saves it with a new modified date, and one that adds a
/// sheet and a defined name first.
const OPENED: [(&str, &str); 2] = [
    ("opened", include_str!("ops/ops-opened.ndjson")),
    ("sheets", include_str!("ops/ops-sheets-opened.ndjson")),
];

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
            session(ops, Some(&source), &target)?;
            writeln!(out, "{}", target.display()).map_err(FixturesGenError::Output)?;
        }
    }
    Ok(())
}

/// Runs the session `ops` over the workbook at `input` (none for a session
/// that creates one) and writes the workbook to `target`.
fn session(ops: &str, input: Option<&Path>, target: &Path) -> Result<(), FixturesGenError> {
    let mut reader = ops.as_bytes();
    let mut salt = <[u8; 16]>::default;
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
