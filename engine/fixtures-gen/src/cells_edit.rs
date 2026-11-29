//! `cells-edit`: each workbook of a folder (`fixtures/`) written again with
//! cells of its first sheet written, the hidden values of its merged ranges
//! cleared and rows appended by `xlsx-graft-write`'s `SheetEdit`, for Excel to
//! open (`make excel:check`).
//!
//! Each `<stem>.<ext>` gives the workbook of the same name in the folder
//! written to. On the first sheet that has a part (a sheet whose part is
//! missing is passed over), when that is a worksheet that can be read
//! (`sheet.rs` says what is written):
//!
//! - the first five cells that hold a value and no formula, and are not in the
//!   range of an array formula, a data table or a table, get a number, a
//!   string, a date, a boolean and an error value, and the sixth (A1 when
//!   there is none and A1 is not in a table) the cell format 0;
//! - a number, a string, a boolean, an error value and a date in `AA2000` to
//!   `AE2000`, where no workbook of `fixtures/` has a cell or a row;
//! - row 500 24 points high, with a number in `AA500`;
//! - `AA1000:AB1001` merged (`AD3000:AE3001` when the sheet has a merged range
//!   or a table over a cell of `AA1000:AB1001`), a string written in its cell
//!   `AB1000` and then the values of the range cleared, and the same clear for
//!   each merged range of the sheet that holds no formula, shares no cell with
//!   a table and holds none of the cells above;
//! - three rows, a number, a string and a date, appended two rows after the
//!   last row of the sheet.
//!
//! No value is written over a cell that holds a formula (A1 gets the cell
//! format 0 even when it holds a formula), and no recalculation is asked for.
//! A value written over a cell that a formula refers to leaves the
//! formula's cached value as it was, and the `calcChain` as it was: Excel
//! shows the cached value until it recalculates, and opens such a workbook
//! without a repair, which is what this command checks (that Excel opens what
//! the writer makes, not that the workbook is consistent). The request for a
//! recalculation (`fullCalcOnLoad` on the workbook part's `calcPr`, and the
//! removal of `calcChain`) is an edit of other parts, which the caller of
//! `SheetEdit::set_cell` makes and this command does not.
//!
//! No cell in the range of a table (its header row, its rows and its totals
//! row) is written over or cleared: Excel repairs a table whose header cell
//! does not hold the string that is the `name` of its `tableColumn`. The
//! tables are the table parts the first sheet's Relationships part targets
//! (`tables.rs`). When one of them cannot be read, or the relationships of the
//! sheet are not all known, no table range is known, so no value and no cell
//! format 0 is written over a cell the sheet has and no merged range the sheet
//! already had is cleared (the merge the command makes is still cleared), and
//! the output says so.
//!
//! An edit the engine refuses for a workbook is not made and the output says
//! so: the tables of the sheet are not known, fewer than five cells to write
//! over, no cell format 0 because A1 is in a table, or a merge refused at both
//! ranges. The output has the path of each workbook written and, for each
//! such edit, an indented line. A workbook the engine refuses or whose
//! package cannot be read is skipped: the output says `skipped`, its path and
//! why, and the rest are written.
//!
//! The workbook `pivot.xlsx` is also written as `pivot-refresh.xlsx`, with the
//! numbers of its sheet `Data` changed and the pivot cache that reads them
//! marked to be refreshed when Excel opens the workbook (`pivot.rs` says
//! what is written): the output has its path, and an indented line for each
//! edit not made, after those of `pivot.xlsx`.

mod pivot;
mod scan;
mod sheet;
mod tables;

#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use crate::repack::{Refusal, codes, io_error, workbooks};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_read::{ReadLimits, SheetKind, Workbook, WorkbookPart};
use xlsx_graft_spool::TempFiles;
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::{PackageEdit, WriteLimits, write_file_atomically};

/// Runs `cells-edit` for `args`, the two directories that follow it: the one
/// the workbooks are read from and the one they are written to, which is
/// created if it does not exist.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [from, to] = args else {
        return Err(FixturesGenError::Usage);
    };
    let to = Path::new(to);
    fs::create_dir_all(to).map_err(io_error(to))?;
    for source in workbooks(Path::new(from))? {
        let target = to.join(source.file_name().unwrap_or_default());
        let mut text = report(&source, &target, write(&source, &target));
        if source.file_stem().is_some_and(|stem| stem == pivot::STEM) {
            let target = to.join(pivot::OUTPUT);
            text.push_str(&report(&source, &target, pivot::write(&source, &target)));
        }
        out.write_all(text.as_bytes())
            .map_err(FixturesGenError::Output)?;
    }
    Ok(())
}

/// The lines printed for the workbook `source` written to `target`, or
/// refused, as `written` says.
fn report(source: &Path, target: &Path, written: Result<Vec<String>, Refusal>) -> String {
    match written {
        Ok(notes) => {
            let lines = notes.iter().map(|note| format!("  {note}\n"));
            std::iter::once(format!("{}\n", target.display()))
                .chain(lines)
                .collect()
        }
        Err(Refusal(detail)) => format!("skipped {}: {detail}\n", source.display()),
    }
}

/// Writes the workbook `source` to `target`; the notes are what was not
/// edited as the module says.
fn write(source: &Path, target: &Path) -> Result<Vec<String>, Refusal> {
    let file = File::open(source)?;
    give(file, target, &mut Diagnostics::new())
}

/// [`write`] for the workbook read from `file`, pushing to `diagnostics`.
fn give(file: File, target: &Path, diagnostics: &mut Diagnostics) -> Result<Vec<String>, Refusal> {
    let limits = WriteLimits::default();
    let Some(mut package) = Package::open(file, &Limits::default(), diagnostics)? else {
        return Err(Refusal(codes(diagnostics)));
    };
    let workbook = Workbook::find(&package, &mut Diagnostics::new());
    let read = workbook.map(|workbook| {
        WorkbookPart::read(
            &mut package,
            &workbook,
            &ReadLimits::default(),
            &mut Diagnostics::new(),
        )
    });
    let book = read.transpose()?.flatten();
    let system = (book.as_ref()).map_or(DateSystem::Compatibility1900, WorkbookPart::date_system);
    let sheets = book.iter().flat_map(|book| book.sheets());
    let first = sheets.filter_map(|sheet| sheet.part()).next();
    let first = first.filter(|part| part.kind() == SheetKind::Worksheet);
    let first = first.and_then(|part| package.parts().get(part.index()));
    let first: Option<PartName> = first.map(|part| part.name().clone());
    let mut notes = Vec::new();
    let mut sheet = None;
    let found = (first.as_ref()).map(|part| scan::scan(&mut package, part));
    if let Some(part) = &first {
        let mut opened = Diagnostics::new();
        sheet = SheetEdit::open(&mut package, part, &limits, &mut opened)?;
        if sheet.is_none() {
            notes.push(format!("did not edit the first sheet: {}", codes(&opened)));
        }
    } else {
        notes.push("did not edit the first sheet: it is not a worksheet".to_owned());
    }
    let mut package_edit = PackageEdit::new(package);
    if let Some(mut edit) = sheet {
        notes.extend(sheet::edit(&mut edit, &found.unwrap_or_default(), system)?);
        edit.apply(&mut package_edit)?;
    }
    finish(package_edit, target, &limits, diagnostics)?;
    Ok(notes)
}

/// Writes the package `package_edit` makes to `target`, pushing to
/// `diagnostics`.
///
/// # Errors
///
/// A [`Refusal`] for the error of writing the file, or the diagnostics the
/// engine pushed when it refused to write the package.
fn finish(
    package_edit: PackageEdit<'_, File>,
    target: &Path,
    limits: &WriteLimits,
    diagnostics: &mut Diagnostics,
) -> Result<(), Refusal> {
    let written = write_file_atomically(target, |file| {
        let finished = package_edit.finish(file, &mut TempFiles::new(), limits, diagnostics);
        Ok(finished?.map(|_| ()))
    })?;
    if written.is_none() {
        return Err(Refusal(codes(diagnostics)));
    }
    Ok(())
}
