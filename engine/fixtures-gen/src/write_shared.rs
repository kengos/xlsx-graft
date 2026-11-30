//! `write-shared` and `write-shared-verified`: write the workbook
//! `shared-<n>` (the values of
//! [`write_shared_book`](crate::write_shared_book)) with the engine's writer,
//! as one sheet `Data` of a `NewWorksheet` whose rows are streamed with a
//! `RowsWriter`, and each string is inline in its cell.
//!
//! `write-shared` replaces the file once the workbook is written.
//! `write-shared-verified` writes it to a temporary file, verifies that file
//! with the host's `save_verified_path` (the default policy and rules, an
//! empty baseline), and replaces the file only when the write introduced no
//! finding as strong as `failOn` and the collector dropped none as strong as
//! `failOn` (past `maxDiagnostics`); otherwise it fails and the file is as it
//! was.
//!
//! They are the programs `make bench:memory` measures to check that the
//! writer's memory, with and without the check, does not grow with the number
//! of rows. The CLI has no command that writes rows yet; when it has, the
//! benchmark measures that command instead.

#[cfg(test)]
mod tests;

use crate::blank::procedure;
use crate::shared::{SHARED_HEADER, row_strings};
use crate::{BookSpec, FixturesGenError, Kind};
use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_diagnostics::{Diagnostics, Severity};
use xlsx_graft_host::{
    Baseline, FailOn, Input, Options, Prepared, Saved, prepare_parts, save_verified_path,
};
use xlsx_graft_spool::{SpoolFactory, TempFiles};
use xlsx_graft_write::blank::{self, Defaults};
use xlsx_graft_write::sheet::NewWorksheet;
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{
    PackageEdit, Row, RowCell, RowsWriter, SpooledRows, WriteError, WriteLimits,
    write_file_atomically,
};

/// The name of the one sheet, as in `shared-<n>`.
const SHEET: &str = "Data";

/// Runs `write-shared` (`verified` false) or `write-shared-verified`
/// (`verified` true) for `args`: a directory, created if it does not exist,
/// and a book `shared-<n>`. The workbook is written to
/// `<dir>/shared-<n>.xlsx`, and its path is a line of `out`.
pub(crate) fn run(
    args: &[OsString],
    out: &mut dyn Write,
    verified: bool,
) -> Result<(), FixturesGenError> {
    let [dir, book] = args else {
        return Err(FixturesGenError::Usage);
    };
    let spec = match BookSpec::parse(book) {
        Ok(spec) if spec.kind == Kind::Shared => spec,
        _ => {
            let given = book.to_string_lossy().into_owned();
            return Err(FixturesGenError::WriteSharedBook(given));
        }
    };
    let dir = Path::new(dir);
    fs::create_dir_all(dir).map_err(|source| FixturesGenError::Io {
        path: dir.to_owned(),
        source,
    })?;
    let path = dir.join(spec.file_name());
    let limits = WriteLimits::default();
    let failed = |detail: String| FixturesGenError::WriteShared {
        path: path.clone(),
        detail,
    };
    let options = check_options(verified).map_err(&failed)?;
    write_book_with(
        &path,
        spec.rows,
        &limits,
        options.as_ref(),
        &mut TempFiles::new(),
    )
    .map_err(|error| failed(error.to_string()))?;
    writeln!(out, "{}", path.display()).map_err(FixturesGenError::Output)
}

/// Whether `command` is `write-shared` (`Some(false)`: the workbook is not
/// verified), `write-shared-verified` (`Some(true)`) or neither (`None`).
pub(crate) fn verified(command: &str) -> Option<bool> {
    match command {
        "write-shared" => Some(false),
        "write-shared-verified" => Some(true),
        _ => None,
    }
}

/// The options to verify the workbook with when `verified` is true, none
/// when it is false.
fn check_options(verified: bool) -> Result<Option<Options>, String> {
    verified.then(default_options).transpose()
}

/// The options of the default policy and rules, as the CLI's `verify` reads
/// them when it is given none.
fn default_options() -> Result<Options, String> {
    options_from(Input::Absent, Input::Absent)
}

/// The options of the policy and the rules, or the codes of the diagnostics
/// `prepare_parts` reports for them.
fn options_from(policy: Input<'_>, rules: Input<'_>) -> Result<Options, String> {
    match prepare_parts(policy, rules) {
        Prepared::Ready(options) => Ok(*options),
        Prepared::Invalid { diagnostics, .. } => {
            let codes: Vec<&str> = diagnostics
                .iter()
                .map(|record| record.diagnostic.code().as_str())
                .collect();
            Err(format!(
                "prepare_parts refuses the policy or the rules: {}",
                codes.join(", ")
            ))
        }
    }
}

/// Writes the workbook of `rows` data rows to `path`, replacing the file
/// there only once the whole workbook is written and, when `check` is the
/// options of a verification, only when the file written introduces no
/// finding as strong as `failOn` and the collector drops none as strong as
/// `failOn` (past `maxDiagnostics`); a workbook that does is an error naming
/// the codes of those findings, or saying that findings were dropped. The
/// rows of the sheet,
/// deflated, are held in memory up to `limits.part_spill_bytes` bytes and in
/// a scratch file from `rows_spools` after that; the scratch files
/// `PackageEdit::finish` needs come from a [`TempFiles`] of its own, so
/// `rows_spools` makes only those of the rows.
fn write_book_with(
    path: &Path,
    rows: u32,
    limits: &WriteLimits,
    check: Option<&Options>,
    rows_spools: &mut dyn SpoolFactory,
) -> Result<(), Box<dyn Error>> {
    let defaults = Defaults::default();
    let mut diagnostics = Diagnostics::new();
    let mut package = blank::package(&defaults)?;
    let mut structure = StructureEdit::open(&mut package, limits, &mut diagnostics)?
        .ok_or("the built-in workbook is not read")?;
    let mut sheet = NewWorksheet::new(structure.strict());
    sheet.rows = Some(shared_rows(rows_spools, limits.part_spill_bytes, rows)?);
    sheet.format = defaults.sheet_format();
    procedure(&mut structure, (SHEET, sheet), None)?;
    let mut edit = PackageEdit::new(package);
    structure.apply(&mut edit)?;
    let write = |file: &mut dyn Write| {
        let finished = edit.finish(file, &mut TempFiles::new(), limits, &mut diagnostics);
        Ok(finished?.map(|_| ()))
    };
    let written = match check {
        None => write_file_atomically(path, write)?,
        Some(options) => {
            let saved = save_verified_path(path, &Baseline::empty(), options, write)?;
            saved.map(kept).transpose()?
        }
    };
    written.ok_or("the workbook is not written")?;
    Ok(())
}

/// `Ok` for a workbook that was kept. For a workbook that was not kept, an
/// error naming, once each, the codes of the findings the write introduced
/// that are as strong as `saved.fail_on`, or saying that findings were
/// dropped when there is none (the collector drops findings past
/// `maxDiagnostics`).
fn kept(saved: Saved) -> Result<(), String> {
    if saved.ok {
        return Ok(());
    }
    let codes: BTreeSet<&str> = saved
        .introduced
        .iter()
        .filter(|record| reaches(record.diagnostic.severity(), saved.fail_on))
        .map(|record| record.diagnostic.code().as_str())
        .collect();
    let named = if codes.is_empty() {
        "findings past maxDiagnostics were dropped".to_owned()
    } else {
        codes.into_iter().collect::<Vec<_>>().join(", ")
    };
    Err(format!(
        "the workbook written fails its verification: {named}"
    ))
}

/// Whether a finding of `severity` fails a save under `fail_on`, as
/// `save_verified_path` decides: an error always, a warning under
/// `failOn` warn, a notice never.
fn reaches(severity: Severity, fail_on: FailOn) -> bool {
    match severity {
        Severity::Error => true,
        Severity::Warn => fail_on == FailOn::Warn,
        Severity::Notice => false,
    }
}

/// The rows of the sheet: the header row, then data row `n` (the worksheet's
/// row `n + 1`) for `n` from 1 to `rows`, each cell with no cell format. The
/// rows, deflated, are held in memory up to `spill_at` bytes and in a
/// scratch file from `spools` after that.
fn shared_rows(
    spools: &mut dyn SpoolFactory,
    spill_at: u64,
    rows: u32,
) -> Result<SpooledRows, WriteError> {
    let mut writer = RowsWriter::new(spools, spill_at, DateSystem::Compatibility1900);
    let [number, first, second] = SHARED_HEADER;
    let header = [
        RowCell::new(1, None, CellValue::String(number)),
        RowCell::new(2, None, CellValue::String(first)),
        RowCell::new(3, None, CellValue::String(second)),
    ];
    writer.push(&Row::new(1, &header))?;
    for n in 1..=rows {
        let [first, second] = row_strings(n);
        let cells = [
            RowCell::new(1, None, CellValue::Integer(i64::from(n))),
            RowCell::new(2, None, CellValue::String(&first)),
            RowCell::new(3, None, CellValue::String(&second)),
        ];
        writer.push(&Row::new(n + 1, &cells))?;
    }
    writer.finish()
}
