//! `blank`: six workbooks made from the built-in blank workbook of
//! `xlsx-graft-write`'s `blank` module, for Excel to open
//! (`make excel:check`).
//!
//! - `blank.xlsx`: the built-in workbook as it is (`Defaults::default()`:
//!   Calibri 11, `defaultRowHeight="15"`), its one sheet `Sheet1` empty.
//! - `blank-created.xlsx`: the create procedure of that module with the same
//!   defaults: a first sheet `Sheet1` (the name of the built-in sheet, so
//!   the built-in sheet is renamed first) with a header row and rows of a
//!   string, a number and a boolean, then a second sheet `Data`, empty.
//! - `blank-font.xlsx`: the same procedure with the font Yu Gothic 11 alone:
//!   no `sheetFormatPr` in its worksheets, so Excel computes the row height
//!   from the font.
//! - `blank-row-height.xlsx`: the same procedure with Yu Gothic 11 and the row
//!   height 20: `defaultRowHeight="20" customHeight="1"`.
//! - `blank-styled.xlsx`: the same procedure with the default font, in a
//!   workbook whose built-in styles part is removed and replaced by
//!   `StylesEdit::blank` with one cell format (bold, a solid fill, the number
//!   format `0.00`) added as `xl/styles2.xml`, which the cells of rows 3 and 4
//!   of the first sheet use, and with core properties of the dates
//!   2026-01-01T00:00:00Z (created) and 2026-11-28T12:34:56Z (modified). The
//!   module `styled` (`blank/styled.rs`) writes this workbook and
//!   `blank-modified.xlsx`.
//! - `blank-modified.xlsx`: `blank-styled.xlsx` opened again and written with
//!   `set_core_dates` of the dates 2026-12-01T00:00:00Z: only its `modified`
//!   changes, since the part exists.
//!
//! The first sheet written by the procedure is a `NewWorksheet` with the
//! `sheetFormatPr` of the defaults when they have one and a `dimension` of
//! `A1:B4`; the sheet `Data` is the empty worksheet `StructureEdit` writes.

mod styled;
#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Seek, Write};
use std::path::Path;
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_write::blank::{self, DefaultFont, DefaultFontError, Defaults};
use xlsx_graft_write::sheet::NewWorksheet;
use xlsx_graft_write::structure::{StructureEdit, StructureError, check_sheet_name};
use xlsx_graft_write::{
    PackageEdit, PartWriter, Row, RowCell, RowsWriter, WriteError, WriteLimits,
    write_file_atomically,
};

/// A workbook written: its file name, whether the create procedure is run
/// on the built-in workbook (else it is written as it is), and the font and
/// the row height given to `Defaults::new`.
struct Book {
    name: &'static str,
    created: bool,
    font: Option<(&'static str, f64)>,
    row_height: Option<f64>,
}

/// The workbooks written, in order.
const BOOKS: [Book; 4] = [
    Book {
        name: "blank.xlsx",
        created: false,
        font: None,
        row_height: None,
    },
    Book {
        name: "blank-created.xlsx",
        created: true,
        font: None,
        row_height: None,
    },
    Book {
        name: "blank-font.xlsx",
        created: true,
        font: Some(("Yu Gothic", 11.0)),
        row_height: None,
    },
    Book {
        name: "blank-row-height.xlsx",
        created: true,
        font: Some(("Yu Gothic", 11.0)),
        row_height: Some(20.0),
    },
];

/// Runs `blank` for `args`, the one directory that follows it, created if it
/// does not exist. Each workbook written is a line of `out`.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [dir] = args else {
        return Err(FixturesGenError::Usage);
    };
    let dir = Path::new(dir);
    fs::create_dir_all(dir).map_err(|source| FixturesGenError::Io {
        path: dir.to_owned(),
        source,
    })?;
    for book in BOOKS {
        let path = dir.join(book.name);
        report(&path, write_book(&path, &book), out)?;
    }
    let styled = dir.join(STYLED);
    report(&styled, styled::write_styled(&styled), out)?;
    let modified = dir.join(MODIFIED);
    report(&modified, styled::write_modified(&styled, &modified), out)
}

/// The file name of the workbook with a styles part of its own.
const STYLED: &str = "blank-styled.xlsx";

/// The file name of the workbook made from [`STYLED`] by `set_core_dates`.
const MODIFIED: &str = "blank-modified.xlsx";

/// Writes `path` as one line of `out` when `written` is `Ok`, and returns
/// the [`FixturesGenError::Blank`] that has `path` as its path and the
/// message of the error when it is an `Err`.
fn report(
    path: &Path,
    written: Result<(), Box<dyn Error>>,
    out: &mut dyn Write,
) -> Result<(), FixturesGenError> {
    written.map_err(|error| FixturesGenError::Blank {
        path: path.to_owned(),
        detail: error.to_string(),
    })?;
    writeln!(out, "{}", path.display()).map_err(FixturesGenError::Output)
}

/// The font of `name` and `size`.
fn font((name, size): (&str, f64)) -> Result<DefaultFont, DefaultFontError> {
    DefaultFont::new(name, size)
}

/// Writes `book` to `path`, replacing the file there only once the whole
/// workbook is written.
fn write_book(path: &Path, book: &Book) -> Result<(), Box<dyn Error>> {
    let font = book.font.map(font).transpose()?;
    let defaults = Defaults::new(font, book.row_height)?;
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut package = blank::package(&defaults)?;
    let mut structure = StructureEdit::open(&mut package, &limits, &mut diagnostics)?
        .ok_or("the built-in workbook is not read")?;
    if book.created {
        create(&mut structure, &defaults, "Sheet1", None)?;
    }
    let mut edit = PackageEdit::new(package);
    structure.apply(&mut edit)?;
    write_edit(path, edit, &limits, &mut diagnostics)
}

/// Writes the package `edit` makes to `path`, replacing the file there only
/// once the whole workbook is written.
pub(crate) fn write_edit<R: Read + Seek>(
    path: &Path,
    edit: PackageEdit<'_, R>,
    limits: &WriteLimits,
    diagnostics: &mut Diagnostics,
) -> Result<(), Box<dyn Error>> {
    let written = write_file_atomically(path, |file| {
        let finished = edit.finish(file, &mut MemorySpools, limits, diagnostics);
        Ok(finished?.map(|_| ()))
    })?;
    written.ok_or("the workbook is not written")?;
    Ok(())
}

/// The create procedure of `blank`'s module documentation, for the first
/// sheet `first`, whose cells of rows 3 and 4 have the cell format `style`
/// (none for the cell format 0), and a further sheet `Data`.
fn create(
    structure: &mut StructureEdit<'_>,
    defaults: &Defaults,
    first: &str,
    style: Option<u32>,
) -> Result<(), Box<dyn Error>> {
    let content = first_sheet(structure.strict(), defaults, style)?;
    procedure(structure, (first, content), Some(("Data", None)))
}

/// The create procedure: adds the sheet named `first` with the worksheet
/// `content` in place of the built-in sheet, then, when `second` is
/// `Some((name, more))`, the sheet `name` with the worksheet `more` (the
/// empty worksheet `StructureEdit` writes when `more` is `None`); when
/// `second` is `None`, no sheet is added after `first`. When `first` is the
/// built-in sheet's name, letter case aside (`check_sheet_name` returns
/// `SheetNameTaken`), the built-in sheet is renamed `Sheet2` before `first`
/// is added. The built-in sheet is deleted after `first` is added. The
/// `rows` and `write-shared` commands (`crate::rows`,
/// `crate::write_shared`) also call this function.
pub(crate) fn procedure(
    structure: &mut StructureEdit<'_>,
    (first, content): (&str, NewWorksheet),
    second: Option<(&str, Option<NewWorksheet>)>,
) -> Result<(), Box<dyn Error>> {
    let mut built_in = blank::SHEET;
    if let Err(StructureError::SheetNameTaken { .. }) = check_sheet_name(first, [blank::SHEET]) {
        structure.rename_sheet(blank::SHEET, "Sheet2")?;
        built_in = "Sheet2";
    }
    structure.add_sheet(first, None, Some(Box::new(content)))?;
    structure.delete_sheet(built_in)?;
    if let Some((name, more)) = second {
        let more = more.map(|sheet| Box::new(sheet) as Box<dyn PartWriter>);
        structure.add_sheet(name, None, more)?;
    }
    Ok(())
}

/// The first sheet: the `sheetFormatPr` of the defaults (none when they have
/// none) and a header row and rows of a string, a number and a boolean, the
/// cells of the last two rows with the cell format `style`.
fn first_sheet(
    strict: bool,
    defaults: &Defaults,
    style: Option<u32>,
) -> Result<NewWorksheet, WriteError> {
    let mut spools = MemorySpools;
    let mut rows = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Compatibility1900);
    let cells = |style, name, value| {
        [
            RowCell::new(1, style, CellValue::String(name)),
            RowCell::new(2, style, value),
        ]
    };
    let plain = |name, value| cells(None, name, value);
    let styled = |name, value| cells(style, name, value);
    rows.push(&Row::new(1, &plain("name", CellValue::String("value"))))?;
    rows.push(&Row::new(2, &plain("a string", CellValue::String("text"))))?;
    rows.push(&Row::new(3, &styled("a number", CellValue::Number(12.5))))?;
    rows.push(&Row::new(4, &styled("a boolean", CellValue::Bool(true))))?;
    let mut sheet = NewWorksheet::new(strict);
    sheet.rows = Some(rows.finish()?);
    sheet.format = defaults.sheet_format();
    Ok(sheet)
}
