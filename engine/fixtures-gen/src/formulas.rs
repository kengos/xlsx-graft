//! `formulas`: each workbook of a folder (`fixtures/`) written again with
//! twelve formulas in its first worksheet, and the workbook with those
//! formulas written again as a workbook an application other than Excel
//! opens, for Excel to open (`make excel:check`).
//!
//! The formulas are the entries of `cells.rs`, in `AA2000` to `AA2011`: new
//! functions that need a prefix (`_xlfn.`, `_xlfn._xlws.`), `LET` and `LAMBDA`
//! with their parameters, dynamic array formulas (with the `cm` of the
//! workbook's metadata part, added to the workbook when it has no `XLDAPR`
//! cell metadata), an array formula, and one formula of each cached value type
//! and with none. Each is made by `xlsx_graft_write::formula::prepare` from the
//! formula as a user writes it, and written with `SheetEdit::set_cell` with a
//! cached value. `StructureEdit::recalculate_on_load` asks Excel to calculate
//! the workbook when it opens it, and removes the calcChain.
//!
//! Each `<stem>.<ext>` of the folder gives two workbooks: `<stem>-formulas.<ext>`
//! (the formulas written into its first worksheet) and
//! `<stem>-other-apps.<ext>` (that workbook with every worksheet written
//! again by `CachedValues`, so that no formula cell has a cached value, and
//! `StructureEdit::set_application`, so that its `docProps/app.xml`, when it
//! has one, says `xlsx-graft` and not Excel). The built-in blank workbook made
//! into one worksheet `Sheet1` by the create procedure gives
//! `formulas-new.xlsx` and `formulas-new-other-apps.xlsx` in the same way.
//!
//! The `formulas` command skips a workbook that the engine refuses, or whose
//! first sheet that has a part is not a worksheet or cannot be read. For that
//! workbook the output says `skipped`, its path and why. The command also
//! removes, from the output folder, the two workbooks of the skipped one: the
//! one written before the refusal and the two a previous run left. A workbook
//! with only some of the formulas would not show whether Excel accepts all of
//! them, and a workbook left by a previous run would stay among the ones to
//! open. The output has the path of each workbook written.

mod cells;
#[cfg(test)]
mod tests;

use crate::FixturesGenError;
use crate::blank::procedure;
use crate::repack::{Refusal, codes, io_error, workbooks};
use cells::{ENTRIES, Entry, Shape};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Cursor, ErrorKind, Read, Seek, Write};
use std::num::NonZeroU32;
use std::path::Path;
use xlsx_graft_cell::{CellRef, CellValue, DateSystem, FormulaKind};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_read::{ReadLimits, SheetKind, Workbook, WorkbookPart};
use xlsx_graft_spool::{MemorySpools, TempFiles};
use xlsx_graft_write::blank::{self, Defaults};
use xlsx_graft_write::formula::prepare;
use xlsx_graft_write::metadata::dynamic_array;
use xlsx_graft_write::sheet::{CachedValues, NewWorksheet, SheetEdit};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{PackageEdit, WriteLimits, write_file_atomically};

/// The name of the workbook made from the blank one, and of its copy for an
/// application other than Excel.
const NEW: &str = "formulas-new.xlsx";
const NEW_OTHER_APPS: &str = "formulas-new-other-apps.xlsx";

/// Runs `formulas` for `args`, the two directories that follow it: the one
/// the workbooks are read from and the one they are written to, which is
/// created if it does not exist.
pub(crate) fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let [from, to] = args else {
        return Err(FixturesGenError::Usage);
    };
    let to = Path::new(to);
    fs::create_dir_all(to).map_err(io_error(to))?;
    let new = to.join(NEW);
    let blank = "the built-in blank workbook";
    let other = to.join(NEW_OTHER_APPS);
    let mut text = report(blank, &new, &other, new_workbook(&new))?;
    for source in workbooks(Path::new(from))? {
        let stem = source.file_stem().unwrap_or_default().to_string_lossy();
        let ext = source.extension().unwrap_or_default().to_string_lossy();
        let with = to.join(format!("{stem}-formulas.{ext}"));
        let other = to.join(format!("{stem}-other-apps.{ext}"));
        let label = source.display().to_string();
        text.push_str(&report(&label, &with, &other, existing(&source, &with))?);
    }
    out.write_all(text.as_bytes())
        .map_err(FixturesGenError::Output)
}

/// The lines printed for the workbook called `label` written to `with`,
/// then, from that, to `other`, or refused, as `written` says. A workbook
/// refused removes `with` and `other`: the one written before the refusal and
/// the ones a previous run left.
///
/// # Errors
///
/// A [`FixturesGenError`] when `with` or `other` exists and cannot be removed.
fn report(
    label: &str,
    with: &Path,
    other: &Path,
    written: Result<(), Refusal>,
) -> Result<String, FixturesGenError> {
    match written.and_then(|()| other_apps(with, other)) {
        Ok(()) => Ok(format!("{}\n{}\n", with.display(), other.display())),
        Err(Refusal(detail)) => {
            remove(with)?;
            remove(other)?;
            Ok(format!("skipped {label}: {detail}\n"))
        }
    }
}

/// Removes the file at `path`, when there is one.
fn remove(path: &Path) -> Result<(), FixturesGenError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(io_error(path)(error)),
        _ => Ok(()),
    }
}

/// Writes the workbook `source` to `target` with the formulas.
fn existing(source: &Path, target: &Path) -> Result<(), Refusal> {
    let mut diagnostics = Diagnostics::new();
    let opened = Package::open(File::open(source)?, &Limits::default(), &mut diagnostics)?;
    let package = opened.ok_or(Refusal(codes(&diagnostics)))?;
    with_formulas(package, target)
}

/// Writes the built-in blank workbook, made into one worksheet `Sheet1` by the
/// create procedure, to `target` with the formulas.
fn new_workbook(target: &Path) -> Result<(), Refusal> {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut package = blank::package(&Defaults::default())?;
    let opened = StructureEdit::open(&mut package, &limits, &mut diagnostics)?;
    let mut structure = opened.ok_or(Refusal(codes(&diagnostics)))?;
    let sheet = NewWorksheet::new(structure.strict());
    procedure(&mut structure, (blank::SHEET, sheet), None)?;
    let mut edit = PackageEdit::new(package);
    structure.apply(&mut edit)?;
    let finished = edit.finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics)?;
    let bytes = finished.ok_or(Refusal(codes(&diagnostics)))?;
    let opened = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics)?;
    with_formulas(opened.ok_or(Refusal(codes(&diagnostics)))?, target)
}

/// Writes `package` to `target` with the formulas in its first worksheet and
/// a request to calculate the workbook when it is opened.
fn with_formulas<R: Read + Seek>(mut package: Package<R>, target: &Path) -> Result<(), Refusal> {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let opened = StructureEdit::open(&mut package, &limits, &mut diagnostics)?;
    let mut structure = opened.ok_or(Refusal(codes(&diagnostics)))?;
    let (first, system) = first_worksheet(&mut package)?;
    let mut edit = PackageEdit::new(package);
    structure.recalculate_on_load();
    structure.apply(&mut edit)?;
    let metadata = dynamic_array(&mut edit, &limits, &mut diagnostics)?;
    let metadata = metadata.ok_or(Refusal(codes(&diagnostics)))?;
    let opened = SheetEdit::open(edit.package_mut(), &first, &limits, &mut diagnostics)?;
    let mut sheet = opened.ok_or(Refusal(codes(&diagnostics)))?;
    for entry in &ENTRIES {
        put(&mut sheet, entry, metadata, system)?;
    }
    sheet.apply(&mut edit)?;
    finish(edit, target, &limits, &mut diagnostics)
}

/// The name of the part of the first sheet of `package` that has one, which
/// must be a worksheet, and the date system of the workbook.
fn first_worksheet<R: Read + Seek>(
    package: &mut Package<R>,
) -> Result<(PartName, DateSystem), Refusal> {
    let book = read_book(package)?;
    let first = book.sheets().iter().find_map(|sheet| sheet.part());
    let first = first.filter(|part| part.kind() == SheetKind::Worksheet);
    let part = first.ok_or(Refusal("the first sheet is not a worksheet".to_owned()))?;
    let name = package.parts().get(part.index()).map(|part| part.name());
    let name = name.ok_or(Refusal(
        "the part of the first worksheet is not in the package".to_owned(),
    ))?;
    Ok((name.clone(), book.date_system()))
}

/// The workbook part of `package`, read.
fn read_book<R: Read + Seek>(package: &mut Package<R>) -> Result<WorkbookPart, Refusal> {
    let found = Workbook::find(package, &mut Diagnostics::new());
    let found = found.ok_or(Refusal("the package has no workbook part".to_owned()))?;
    let limits = ReadLimits::default();
    let read = WorkbookPart::read(package, &found, &limits, &mut Diagnostics::new())?;
    read.ok_or(Refusal("the workbook part cannot be read".to_owned()))
}

/// Writes the formula of `entry` in `sheet`, with the dynamic array
/// `metadata` number when it is written as a dynamic array formula.
fn put(
    sheet: &mut SheetEdit,
    entry: &Entry,
    metadata: NonZeroU32,
    system: DateSystem,
) -> Result<(), Refusal> {
    let prepared = prepare(entry.formula)?;
    let kind = kind_of(entry.shape, prepared.spills, metadata)?;
    let value = CellValue::Formula {
        text: &prepared.text,
        kind,
        result: entry.result,
    };
    let _ = sheet.set_cell(CellRef::parse(entry.at)?, &value, None, system)?;
    Ok(())
}

/// How a formula of `shape`, which `prepare` says spills or not, is written.
fn kind_of(shape: Shape, spills: bool, metadata: NonZeroU32) -> Result<FormulaKind, Refusal> {
    match (shape, spills) {
        (Shape::Array(last), _) => array(last),
        (Shape::Spill(last), true) => dynamic_array_of(last, metadata),
        _ => Ok(FormulaKind::Normal),
    }
}

/// The kind of an array formula whose range ends at `last`.
fn array(last: &str) -> Result<FormulaKind, Refusal> {
    let last = CellRef::parse(last)?;
    Ok(FormulaKind::Array { last })
}

/// The kind of a dynamic array formula whose range ends at `last`, with the
/// metadata number `metadata`.
fn dynamic_array_of(last: &str, metadata: NonZeroU32) -> Result<FormulaKind, Refusal> {
    let last = CellRef::parse(last)?;
    Ok(FormulaKind::DynamicArray { last, metadata })
}

/// Writes the workbook `source` to `target` for an application other than
/// Excel: every worksheet without the cached values of its formula cells, and
/// `xlsx-graft` as the Application.
fn other_apps(source: &Path, target: &Path) -> Result<(), Refusal> {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let opened = Package::open(File::open(source)?, &Limits::default(), &mut diagnostics)?;
    let mut package = opened.ok_or(Refusal(codes(&diagnostics)))?;
    let book = read_book(&mut package)?;
    let parts = book.sheets().iter().filter_map(|sheet| sheet.part());
    let parts = parts.filter(|part| part.kind() == SheetKind::Worksheet);
    let found = parts.filter_map(|part| package.parts().get(part.index()));
    let names: Vec<PartName> = found.map(|part| part.name().clone()).collect();
    let opened = StructureEdit::open(&mut package, &limits, &mut diagnostics)?;
    let mut structure = opened.ok_or(Refusal(codes(&diagnostics)))?;
    let mut edit = PackageEdit::new(package);
    structure.set_application();
    structure.apply(&mut edit)?;
    for name in names {
        edit.replace(&name, Box::new(CachedValues::new(limits)))?;
    }
    finish(edit, target, &limits, &mut diagnostics)
}

/// Writes the package `edit` makes to `target`, replacing the file there only
/// once the whole workbook is written.
///
/// # Errors
///
/// A [`Refusal`] for the error of writing the file, or the diagnostics the
/// engine pushed when it refused to write the package.
fn finish<R: Read + Seek>(
    edit: PackageEdit<'_, R>,
    target: &Path,
    limits: &WriteLimits,
    diagnostics: &mut Diagnostics,
) -> Result<(), Refusal> {
    let write = |file: &mut dyn Write| {
        let finished = edit.finish(file, &mut TempFiles::new(), limits, diagnostics);
        Ok(finished?.map(|_| ()))
    };
    let written = write_file_atomically(target, write)?;
    written.ok_or(Refusal(codes(diagnostics)))
}
