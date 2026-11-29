//! `write-shared`: writes the workbook `shared-<n>` (the values of
//! [`write_shared_book`](crate::write_shared_book)) with the engine's writer,
//! as one sheet `Data` of a `NewWorksheet` whose rows are streamed with a
//! `RowsWriter`, and each string is inline in its cell.
//!
//! It is the program `make bench:memory` measures to check that the writer's
//! memory does not grow with the number of rows. The CLI has no command that
//! writes rows yet; when it has, the benchmark measures that command instead.

#[cfg(test)]
mod tests;

use crate::blank::procedure;
use crate::shared::{SHARED_HEADER, row_strings};
use crate::{BookSpec, FixturesGenError, Kind};
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_diagnostics::Diagnostics;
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

/// Runs `write-shared` for `args`: a directory, created if it does not
/// exist, and a book `shared-<n>`. The workbook is written to
/// `<dir>/shared-<n>.xlsx`, and its path is a line of `out`.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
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
    write_book_with(&path, spec.rows, &limits, &mut TempFiles::new()).map_err(|error| {
        FixturesGenError::WriteShared {
            path: path.clone(),
            detail: error.to_string(),
        }
    })?;
    writeln!(out, "{}", path.display()).map_err(FixturesGenError::Output)
}

/// Writes the workbook of `rows` data rows to `path`, replacing the file
/// there only once the whole workbook is written. The rows of the sheet,
/// deflated, are held in memory up to `limits.part_spill_bytes` bytes and in
/// a scratch file from `rows_spools` after that; the scratch files
/// `PackageEdit::finish` needs come from a [`TempFiles`] of its own, so
/// `rows_spools` makes only those of the rows.
fn write_book_with(
    path: &Path,
    rows: u32,
    limits: &WriteLimits,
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
    let written = write_file_atomically(path, |file| {
        let finished = edit.finish(file, &mut TempFiles::new(), limits, &mut diagnostics);
        Ok(finished?.map(|_| ()))
    })?;
    written.ok_or("the workbook is not written")?;
    Ok(())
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
