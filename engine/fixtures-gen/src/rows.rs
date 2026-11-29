//! `rows`: two workbooks, `rows-added.xlsx` and `rows-replaced.xlsx`, for
//! Excel to open (`make excel:check`). Both have rows of 14 columns streamed
//! with a `RowsWriter` (the `RowsWriter` moves the deflated rows to a scratch
//! file once they pass 64 KiB, so they also test rows held in a scratch
//! file), and every 500th row is 30 points high.
//!
//! `rows-replaced.xlsx` is `chart.xlsx` of the fixtures folder with the rows of
//! its first sheet replaced (`replaced.rs` says how). The rest of this
//! description is of `rows-added.xlsx`, whose first sheet `Rows` is a
//! `NewWorksheet` of 5,000 rows.
//!
//! The workbook is made from the built-in blank workbook by the create
//! procedure of [`crate::blank`]: the sheet `Rows`, then a second sheet
//! `Empty`, a `NewWorksheet` with no rows (`<dimension ref="A1"/>`).
//! The sheet `Rows` has the `sheetFormatPr` of the defaults, widths for
//! columns A to D and F, the first row frozen, the merged cells `AA1:AB2`
//! (outside the data) and a protection with no password. The 14 columns of
//! its rows are described in [`data`]: strings, numbers, booleans, error
//! values, dates, times, date-times, elapsed times and a cell that has a cell
//! format and no value. The cell formats of the dates, times, date-times and
//! elapsed times are added to the blank workbook's styles part with
//! `StylesEdit`. No shared string is used: the blank workbook has no
//! shared strings part, and the strings are inline.

mod data;
mod replaced;
#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use data::{Formats, rows};
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::TempFiles;
use xlsx_graft_style::{StyleLimits, StylesEdit};
use xlsx_graft_write::blank::{self, Defaults};
use xlsx_graft_write::sheet::{
    CellRange, ColumnWidth, Columns, FrozenPanes, MergedCells, NewWorksheet, SheetProtection,
};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{PackageEdit, WriteLimits, write_file_atomically};

/// The workbook written.
const BOOK: &str = "rows-added.xlsx";

/// The name of the first sheet.
const FIRST: &str = "Rows";

/// The name of the second sheet.
const SECOND: &str = "Empty";

/// Runs `rows` for `args`, the two directories that follow it: the one
/// `chart.xlsx` is read from (the fixtures folder) and the one the workbooks
/// are written to, created if it does not exist. Each workbook written is a
/// line of `out`.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [from, to] = args else {
        return Err(FixturesGenError::Usage);
    };
    let to = Path::new(to);
    fs::create_dir_all(to).map_err(|source| FixturesGenError::Io {
        path: to.to_owned(),
        source,
    })?;
    let added = to.join(BOOK);
    write_book(&added).map_err(rows_error(&added))?;
    writeln!(out, "{}", added.display()).map_err(FixturesGenError::Output)?;
    let source = Path::new(from).join(replaced::SOURCE);
    let replaced = to.join(replaced::BOOK);
    replaced::write(&source, &replaced).map_err(rows_error(&replaced))?;
    writeln!(out, "{}", replaced.display()).map_err(FixturesGenError::Output)
}

/// The error `run` returns for the workbook at `path` that could not be
/// written.
fn rows_error(path: &Path) -> impl Fn(Box<dyn Error>) -> FixturesGenError + '_ {
    |error| FixturesGenError::Rows {
        path: path.to_owned(),
        detail: error.to_string(),
    }
}

/// Writes the workbook to `path`, replacing the file there only once the
/// whole workbook is written.
fn write_book(path: &Path) -> Result<(), Box<dyn Error>> {
    let defaults = Defaults::default();
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut package = blank::package(&defaults)?;
    let styles_name = (package.parts().iter())
        .map(|part| part.name().clone())
        .find(|name| name.as_str() == "/xl/styles.xml")
        .ok_or("the built-in workbook has no styles part")?;
    let mut styles = StylesEdit::read(
        blank::styles(defaults.font()).as_bytes(),
        &StyleLimits::default(),
    )?;
    let formats = Formats::add(&mut styles)?;
    let mut structure = StructureEdit::open(&mut package, &limits, &mut diagnostics)?
        .ok_or("the built-in workbook is not read")?;
    let mut first = NewWorksheet::new(structure.strict());
    first.rows = Some(rows(&mut TempFiles::new(), &formats, false)?);
    first.format = defaults.sheet_format();
    let widths = vec![ColumnWidth::new(1, 4, 18.0)?, ColumnWidth::new(6, 6, 24.0)?];
    first.columns = Some(Columns::new(widths)?);
    first.panes = Some(FrozenPanes::new(1, 0)?);
    first.merges = Some(MergedCells::new(vec![CellRange::parse("AA1:AB2")?])?);
    first.protection = Some(SheetProtection::default());
    let second = NewWorksheet::new(structure.strict());
    crate::blank::procedure(&mut structure, (FIRST, first), Some((SECOND, Some(second))))?;
    let mut edit = PackageEdit::new(package);
    structure.apply(&mut edit)?;
    edit.replace(&styles_name, Box::new(styles))?;
    let written = write_file_atomically(path, |file| {
        let finished = edit.finish(file, &mut TempFiles::new(), &limits, &mut diagnostics);
        Ok(finished?.map(|_| ()))
    })?;
    written.ok_or("the workbook is not written")?;
    Ok(())
}
