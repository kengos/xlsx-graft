//! xlsx-graft fixtures-gen: writes large workbooks, too large to commit,
//! for the reader's benchmarks (`make bench:compare`, `make bench:cli`,
//! bench/ruby/) and, later, tests on large workbooks. They are written with
//! rust_xlsxwriter, a writer other than xlsx-graft, so that the reader can
//! be checked against workbooks the xlsx-graft writer did not write.
//!
//! `make fixtures:generate` runs the binary as
//! `xlsx-graft-fixtures-gen <dir>`, which writes [`DEFAULT_BOOKS`] into
//! `<dir>` (`fixtures/generated/`, which git ignores: the workbooks are
//! too large to commit): `rows-100000.xlsx`, `rows-1000000.xlsx`,
//! `shared-100000.xlsx` and `shared-1000000.xlsx`.
//! `xlsx-graft-fixtures-gen <dir> <book>...` writes the workbooks given
//! instead, each `rows-<n>` ([`write_rows_book`]: strings in their cells)
//! or `shared-<n>` ([`write_shared_book`]: strings all different, in the
//! shared strings table), with `<n>` data rows.
//!
//! `xlsx-graft-fixtures-gen repack <fixtures-dir> <dir>` is another
//! command (`make fixtures:repack`): it writes each workbook of
//! `<fixtures-dir>` again with the engine's writer, to see whether Excel
//! opens what the writer makes.
//!
//! `xlsx-graft-fixtures-gen cells <dir>` is the third command
//! (`make fixtures:cells`): it writes `cells-1900.xlsx`,
//! `cells-1900-strict.xlsx` and `cells-1904.xlsx` into `<dir>`, workbooks
//! of cell values (strings, numbers, booleans, error values, dates and
//! times, shared strings) written with the engine's cell writer, to see
//! whether Excel opens what the writer makes.
//!
//! `xlsx-graft-fixtures-gen styles <fixtures-dir> <dir>` is the fourth
//! command (`make fixtures:styles`): it gives the cell formats of the `xlsx-graft-style`
//! crate to cells A1 to A18 of the first worksheet of each workbook of
//! `<fixtures-dir>`, one format to a cell, by writing the workbook again with
//! the engine's writer, to see whether Excel opens what `StylesEdit` writes
//! and shows each format as it is meant to be shown.
//!
//! `xlsx-graft-fixtures-gen structure <fixtures-dir> <dir>` is the fifth
//! command (`make fixtures:structure`): it writes each workbook of
//! `<fixtures-dir>` twice with the engine's `StructureEdit`,
//! `<stem>-rename.<ext>` (the first sheet renamed, a sheet added first, the
//! last sheet moved, a defined name set) and `<stem>-delete.<ext>` (a sheet
//! added last, the first sheet deleted), to see whether Excel opens what it
//! writes. It prints the references the edit kept as they were, and says
//! which workbooks it skipped and why.
//!
//! `xlsx-graft-fixtures-gen layout <fixtures-dir> <dir>` is the sixth
//! command (`make fixtures:layout`): it writes each workbook of
//! `<fixtures-dir>` again with the engine's `SheetEdit` and `StructureEdit`:
//! on its first sheet cells merged, column widths and row heights, frozen
//! panes and a protection with a password, and in the workbook the last
//! sheet active, the second sheet hidden and the third very hidden, to see
//! whether Excel opens what they write. It says which edits the engine
//! refused for a workbook and so were not made.
//!
//! `xlsx-graft-fixtures-gen blank <dir>` is the seventh command
//! (`make fixtures:blank`): it writes `blank.xlsx` (the built-in blank
//! workbook of `xlsx-graft-write` as it is), `blank-created.xlsx` (a workbook
//! made from it by the create procedure: a first sheet `Sheet1` with values
//! and a second sheet `Data`), `blank-font.xlsx` (the same with the font Yu
//! Gothic 11 and no `sheetFormatPr`, so Excel computes the row height from
//! the font), `blank-row-height.xlsx` (the same with Yu Gothic 11 and the row
//! height 20), `blank-styled.xlsx` (the create procedure with a styles part
//! of `StylesEdit::blank` with a cell format, added as `xl/styles2.xml` in
//! place of the built-in one, and a `docProps/core.xml` with created and
//! modified dates) and
//! `blank-modified.xlsx` (that workbook with its modified date written anew
//! by `set_core_dates`), to see whether Excel opens what the writer makes.
//!
//! `xlsx-graft-fixtures-gen rows <fixtures-dir> <dir>` is the eighth command
//! (`make fixtures:rows`): it writes `rows-added.xlsx` and
//! `rows-replaced.xlsx` into `<dir>`, to see whether Excel opens what the
//! writer makes. `rows-added.xlsx` is made from the built-in blank workbook by
//! the create procedure. Its first sheet `Rows` is a `NewWorksheet` of 5,000
//! rows streamed with a `RowsWriter` (strings that need `_xHHHH_` escapes or
//! are cut, numbers, booleans, error values, dates, times, date-times,
//! elapsed times and a cell with a format and no value, and every 500th row
//! 30 points high). Its second sheet `Empty` has no rows.
//! `rows-replaced.xlsx` is `chart.xlsx` of `<fixtures-dir>` with the rows of
//! its sheet replaced (`SheetEdit::replace_rows`) by the same 5,000 rows and
//! a last row 5,002 that has a height and no cell, with column widths and a
//! frozen row set by the same `SheetEdit`.
//!
//! `xlsx-graft-fixtures-gen row-height <dir>` is the ninth command
//! (`make fixtures:row-height`): it writes ten workbooks into `<dir>` whose
//! first sheet `Sheet1` has the same two rows (row 1 with no height, row 2
//! with the height `ht` and `customHeight="1"`) under different fonts of the
//! Normal cell style, `sheetFormatPr` and `x14ac:dyDescent`, to see what row
//! height Excel for Mac shows for each (`make excel:check ... ROWS=...`).
//! Each is made from the built-in blank workbook with its worksheet part
//! replaced in every workbook, its styles part also replaced in three (6, 7
//! and 10), and a theme part added (not replaced) in one (10); no engine
//! writer changes.
//!
//! `xlsx-graft-fixtures-gen cells-edit <fixtures-dir> <dir>` is the tenth
//! command (`make fixtures:cells-edit`): it writes each workbook of
//! `<fixtures-dir>` again with the engine's `SheetEdit` on its first sheet:
//! values written over cells the sheet has, cells and a row that the sheet
//! lacks, the hidden values of merged ranges cleared, and rows appended at the
//! end of the sheet, to see whether Excel opens what it writes. It says which
//! edits the engine refused for a workbook and so were not made. From
//! `pivot.xlsx` it also writes `pivot-refresh.xlsx`: the numbers of the table
//! on the sheet `Data` changed, and the pivot cache that reads it set to be
//! refreshed when Excel opens the workbook (`PivotRefresh`).
//!
//! `xlsx-graft-fixtures-gen write-shared <dir> shared-<n>` is the eleventh
//! command (`make bench:memory` runs it): it writes `shared-<n>.xlsx` into
//! `<dir>` with the engine's writer, the values of [`write_shared_book`] in
//! one sheet `Data` of a `NewWorksheet` whose rows are streamed with a
//! `RowsWriter`, so that the benchmark measures the writer's memory on the
//! same rows the reader's benchmarks read.
//!
//! `xlsx-graft-fixtures-gen write-shared-verified <dir> shared-<n>` is the
//! twelfth command (`make bench:memory` runs it too): it writes the same
//! workbook as `write-shared`, to a temporary file, verifies that file with
//! the host's `save_verified_path` (the default policy and rules, an empty
//! baseline) and replaces `<dir>/shared-<n>.xlsx` only when the write
//! introduced no finding as strong as `failOn` and the collector dropped none
//! as strong as `failOn` (past `maxDiagnostics`), so that the benchmark
//! measures the writer's memory with the check.
//!
//! `xlsx-graft-fixtures-gen ops <fixtures-dir> <dir>` is the thirteenth command
//! (`make fixtures:ops`): it writes workbooks with the write sessions of
//! `xlsx-graft-host`, whose ops are NDJSON files of `src/ops/`:
//! `ops-create.xlsx` (`create`, `addSheet` `Sheet1` and `save` with created
//! and modified dates, a workbook of one empty sheet with a
//! `docProps/core.xml`), `ops-create-font.xlsx` (the same with the font Yu
//! Gothic 11 and the row height 20), `ops-sheets.xlsx` (`create`, the sheet
//! ops and a `style` declaration), `ops-rows.xlsx` (`create`, two sheets added,
//! three `style` declarations, a `rows` op, three `cell` ops, a `merge`, two
//! `columnWidth` ops, a `freezePanes` and a `protectSheet` with a password)
//! and, for each workbook of `<fixtures-dir>`, `<stem>-opened.<ext>` (`open`
//! and `save` with the modified date), `<stem>-sheets.<ext>` (`open`, a sheet
//! added first, a defined name set and the sheet made active, and `save`) and
//! `<stem>-rows.<ext>` (`open`, a sheet added first with rows that use two
//! styles, and `save`) and `<stem>-layout.<ext>` (`open`, then on its first
//! worksheet a `merge`, an `unmerge`, two `columnWidth` ops, three `rowHeight`
//! ops, a `freezePanes` and a `protectSheet` with a password, and `save`) and
//! `<stem>-cells.<ext>` (`open`, two `style` declarations, then on its first
//! worksheet `cell` ops: a style alone on each of `A1:C3`, and in `AA2000` to
//! `AF2000` a value, a value with a style, two styles on one cell, a replaced
//! format, `null` and a formula, and `save`), to see whether Excel opens what
//! the sessions write.
//!
//! `xlsx-graft-fixtures-gen ops-worst <dir>` and
//! `xlsx-graft-fixtures-gen write-ops <ops.ndjson> <out.xlsx>` are the
//! fourteenth and fifteenth commands (`make bench:memory` runs them): the
//! first writes the NDJSON of a write session whose lines are the most work
//! to read (`src/ops_worst.rs` says which), the second runs a session from a
//! file with the host's `write_path`, so that the benchmark measures the peak
//! memory of reading the lines of a session.
//!
//! `xlsx-graft-fixtures-gen formulas <fixtures-dir> <dir>` is the sixteenth
//! command (`make fixtures:formulas`): it writes each workbook of
//! `<fixtures-dir>` twice, `<stem>-formulas.<ext>` (twelve formulas in
//! `AA2000` to `AA2011` of its first worksheet, written with `prepare`,
//! `SheetEdit::set_cell` and the dynamic array metadata, and calculated when
//! Excel opens the workbook) and `<stem>-other-apps.<ext>` (that workbook with
//! the cached values of every worksheet removed and `xlsx-graft` as the
//! Application), and the same two from the built-in blank workbook
//! (`formulas-new.xlsx` and `formulas-new-other-apps.xlsx`), to see whether
//! Excel opens what the writer makes and which values it calculates. It says
//! which workbooks it skipped and why.
//!
//! The binary prints the path of each workbook once it is written, and
//! exits 0. It exits 2 when the arguments are not a directory followed by
//! books of that form with `<n>` from 1 to [`MAX_ROWS`], when `repack`,
//! `styles`, `structure`, `layout`, `formulas`, `cells-edit` or `ops` is not
//! followed by two directories, when `cells`, `blank`, `rows` or `row-height`
//! is not followed by one directory, or when `write-shared` or
//! `write-shared-verified` is not followed by a directory and a `shared-<n>`
//! book, or when `ops-worst` is not followed by one directory or `write-ops`
//! by two paths, and 1 when a workbook cannot be written
//! (for `write-shared-verified`, also when its verification finds a finding the
//! write introduced that is as strong as `failOn`, or findings dropped past
//! `maxDiagnostics` that are) or its path cannot be printed ([`FixturesGenError::exit_status`]).

mod blank;
mod book;
mod cells;
mod cells_edit;
mod error;
mod formulas;
mod layout;
mod ops;
mod ops_worst;
mod repack;
mod row_height;
mod rows;
mod shared;
mod spec;
mod structure;
mod styles;
mod write_shared;

pub use book::{ROWS_HEADER, write_rows_book};
pub use error::FixturesGenError;
pub use shared::{SHARED_HEADER, write_shared_book};
pub use spec::{BookSpec, DEFAULT_BOOKS, Kind};

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The largest data row count a workbook may have: the 1,048,576 rows of
/// an Excel worksheet, which rust_xlsxwriter writes up to, less the header
/// row.
pub const MAX_ROWS: u32 = 1_048_575;

/// Writes the workbooks `args` asks for, as the binary does: `args` is the
/// command line after the program name, a directory followed by books
/// (`rows-<n>` or `shared-<n>`, see [`BookSpec::parse`]), and the
/// directory is created if it does not exist. Each workbook is written to
/// `<file name>.part` in that directory, then renamed to its file name
/// ([`BookSpec::file_name`]), so a write that stops part way leaves a
/// workbook already under that name as it was. Once renamed, the
/// workbook's path is written to `out` as a line.
///
/// When the first argument is `repack`, `styles`, `structure`, `layout`,
/// `formulas`, `cells-edit` or `ops`, the command is that one's instead: two
/// directories follow it, and a directory named `repack`, `styles`,
/// `structure`, `layout`, `formulas`, `cells-edit` or `ops` is written
/// `./repack`, `./styles`, `./structure`, `./layout`, `./formulas`,
/// `./cells-edit` or `./ops`. When the first argument is `cells`, `blank`,
/// `rows` or `row-height`, one directory follows it, and a directory named
/// `cells`, `blank`, `rows` or `row-height` is written `./cells`, `./blank`,
/// `./rows` or `./row-height`. When the first argument is `write-shared` or
/// `write-shared-verified`, a directory and a book `shared-<n>` follow it, and
/// a directory named `write-shared` or `write-shared-verified` is written
/// `./write-shared` or `./write-shared-verified`.
///
/// # Errors
///
/// [`FixturesGenError`]: the arguments are not a directory followed by
/// books, the directory cannot be created, a workbook cannot be written
/// or renamed, or writing a line to `out` fails.
pub fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    if let Some((command, rest)) = args.split_first() {
        if let Some(verified) = command.to_str().and_then(write_shared::verified) {
            return write_shared::run(rest, out, verified);
        }
        match command.to_str() {
            Some("repack") => return repack::run(rest, out),
            Some("cells") => return cells::run(rest, out),
            Some("blank") => return blank::run(rest, out),
            Some("rows") => return rows::run(rest, out),
            Some("row-height") => return row_height::run(rest, out),
            Some("styles") => return styles::run(rest, out),
            Some("structure") => return structure::run(rest, out),
            Some("layout") => return layout::run(rest, out),
            Some("formulas") => return formulas::run(rest, out),
            Some("cells-edit") => return cells_edit::run(rest, out),
            Some("ops") => return ops::run(rest, out),
            Some("ops-worst") => return ops_worst::generate(rest, out),
            Some("write-ops") => return ops_worst::write(rest, out),
            _ => {}
        }
    }
    let (dir, books) = parse(args)?;
    fs::create_dir_all(&dir).map_err(|source| FixturesGenError::Io {
        path: dir.clone(),
        source,
    })?;
    for book in books {
        let path = dir.join(book.file_name());
        let part = dir.join(format!("{}.part", book.file_name()));
        book.write(&part).map_err(|source| FixturesGenError::Xlsx {
            path: part.clone(),
            source,
        })?;
        fs::rename(&part, &path).map_err(|source| FixturesGenError::Io {
            path: path.clone(),
            source,
        })?;
        writeln!(out, "{}", path.display()).map_err(FixturesGenError::Output)?;
    }
    Ok(())
}

/// The directory and the books `args` gives: [`DEFAULT_BOOKS`] when it
/// gives a directory alone.
fn parse(args: &[OsString]) -> Result<(PathBuf, Vec<BookSpec>), FixturesGenError> {
    let (dir, names) = args.split_first().ok_or(FixturesGenError::Usage)?;
    let mut books = names
        .iter()
        .map(|name| BookSpec::parse(name))
        .collect::<Result<Vec<BookSpec>, FixturesGenError>>()?;
    if books.is_empty() {
        books = DEFAULT_BOOKS.to_vec();
    }
    Ok((Path::new(dir).to_path_buf(), books))
}

#[cfg(test)]
mod tests;
