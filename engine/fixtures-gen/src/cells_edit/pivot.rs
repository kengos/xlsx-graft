//! `pivot-refresh.xlsx`: the workbook `pivot.xlsx` of `fixtures/` with the
//! numbers of the table on its sheet `Data` changed and the pivot cache that
//! reads the table marked to be refreshed when Excel opens the workbook
//! (`xlsx-graft-write`'s `PivotRefresh`), for `make excel:check` and a person
//! on a Mac to see the pivot table add up the new numbers.
//!
//! On the sheet `Data`, with `SheetEdit`: `B2` to `B5` get the numbers
//! 200, 300, 500 and 100, and `AA2000` gets a number, where the workbook has
//! no cell. `B2` to `B5` are the body of the table (the header row is row 1
//! and Excel repairs a table whose header cell is written over, so no cell of
//! it is touched). They are written only when a table of the sheet has no
//! totals row (`totalsRowCount` is absent or 0) and a range that holds `B2`
//! to `B5` under its first row, and none of the cells holds a formula or is in
//! the range of an array formula or a data table; else no number is written
//! there and the output says so. Then `PivotRefresh::apply` is given the part
//! of `Data`, which sets `refreshOnLoad="1"` on each pivot cache definition
//! whose source is on that sheet; the output says so when it set none.
//! `worksheetSource`'s `ref` is not widened, so the number at `AA2000` is not
//! in the range of the pivot table's source.
//!
//! The other sheets are written as they were: the edits of the first sheet
//! that `cells-edit` makes for every workbook are in `pivot.xlsx` of the
//! output, not in this workbook.

use super::scan::{self, overlap};
use super::tables::{self, Table};
use crate::repack::{Refusal, codes};
use std::fs::File;
use std::path::Path;
use xlsx_graft_cell::{CellRef, CellValue, DateSystem};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_read::{ReadLimits, SheetKind, Workbook, WorkbookPart};
use xlsx_graft_write::pivot::PivotRefresh;
use xlsx_graft_write::sheet::{CellRange, SheetEdit};
use xlsx_graft_write::{PackageEdit, WriteLimits};

#[cfg(test)]
mod tests;

/// The stem of the workbook this is made from.
pub(super) const STEM: &str = "pivot";

/// The file name of the workbook written.
pub(super) const OUTPUT: &str = "pivot-refresh.xlsx";

/// The sheet whose cells change and whose pivot caches are marked.
const SHEET: &str = "Data";

/// The cells written with [`NUMBERS`]: the body of the table's second column.
const BODY: &str = "B2:B5";

/// The numbers written in the cells of [`BODY`], in order.
const NUMBERS: [i64; 4] = [200, 300, 500, 100];

/// The cell outside the table that gets a number.
const FAR: &str = "AA2000";

/// Writes `pivot-refresh.xlsx` to `target` from the workbook `source`; the
/// notes are what was not edited as the module says.
pub(super) fn write(source: &Path, target: &Path) -> Result<Vec<String>, Refusal> {
    let file = File::open(source)?;
    give(file, target, &mut Diagnostics::new())
}

/// [`write`] for the workbook read from `file`, pushing to `diagnostics`.
fn give(file: File, target: &Path, diagnostics: &mut Diagnostics) -> Result<Vec<String>, Refusal> {
    let limits = WriteLimits::default();
    let Some(mut package) = Package::open(file, &Limits::default(), diagnostics)? else {
        return Err(Refusal(codes(diagnostics)));
    };
    let (part, system) = data_sheet(&mut package)?;
    let body = CellRange::parse(BODY)?;
    let tables = tables::read(&mut package, &part);
    let found = scan::scan(&mut package, &part);
    let cell = |at: &CellRef| CellRange::new(*at, *at);
    let writable = (tables.as_deref()).is_some_and(|tables| covers(tables, body))
        && !found.formulas.iter().any(|at| overlap(body, cell(at)))
        && !found.owned.iter().any(|owned| overlap(body, *owned));
    let mut opened = Diagnostics::new();
    let Some(mut edit) = SheetEdit::open(&mut package, &part, &limits, &mut opened)? else {
        return Err(Refusal(codes(&opened)));
    };
    let mut notes = Vec::new();
    if writable {
        for (row, number) in (2..).zip(NUMBERS) {
            let at = CellRef::parse(&format!("B{row}"))?;
            let _ = edit.set_cell(at, &CellValue::Integer(number), None, system)?;
        }
    } else {
        notes.push(format!(
            "wrote no number over {BODY} of {SHEET}: every table of the sheet has a totals row or a range that does not hold {BODY} under its first row, or one of the cells holds a formula or is in the range of an array formula or a data table, or the tables of the sheet are not known"
        ));
    }
    let far = CellRef::parse(FAR)?;
    let _ = edit.set_cell(far, &CellValue::Integer(2000), None, system)?;
    let pivot = PivotRefresh::open(&mut package, &limits, &mut Diagnostics::new())?;
    let mut package_edit = PackageEdit::new(package);
    edit.apply(&mut package_edit)?;
    let marked = (pivot.map(|pivot| pivot.apply(&mut package_edit, &[part]))).transpose()?;
    if marked.unwrap_or_default().is_empty() {
        notes.push(format!(
            "set no refreshOnLoad: no pivot cache definition is based on the sheet {SHEET}, or the workbook cannot be read as the pivot refresh reads it"
        ));
    }
    super::finish(package_edit, target, &limits, diagnostics)?;
    Ok(notes)
}

/// The part of the worksheet [`SHEET`] and the date system of the workbook of
/// `package`.
///
/// # Errors
///
/// A [`Refusal`] when the workbook has no worksheet of that name whose part is
/// known, or for the error of reading the package.
fn data_sheet(package: &mut Package<File>) -> Result<(PartName, DateSystem), Refusal> {
    let workbook = Workbook::find(package, &mut Diagnostics::new());
    let read = workbook.map(|workbook| {
        let limits = ReadLimits::default();
        WorkbookPart::read(package, &workbook, &limits, &mut Diagnostics::new())
    });
    let book = read.transpose()?.flatten();
    let system = (book.as_ref()).map_or(DateSystem::Compatibility1900, WorkbookPart::date_system);
    let sheets = book.iter().flat_map(|book| book.sheets());
    let part = sheets
        .filter(|sheet| sheet.name() == SHEET)
        .find_map(|sheet| sheet.part());
    let part = part.filter(|part| part.kind() == SheetKind::Worksheet);
    let part = part.and_then(|part| package.parts().get(part.index()));
    let name = part.map(|part| part.name().clone());
    let name =
        name.ok_or_else(|| Refusal(format!("the workbook has no worksheet named {SHEET}")))?;
    Ok((name, system))
}

/// Whether a table of `tables` has no totals row and a range that holds `body`
/// under its first row (the header row).
fn covers(tables: &[Table], body: CellRange) -> bool {
    let (first, last) = (body.first(), body.last());
    tables.iter().any(|table| {
        let (top, bottom) = (table.range.first(), table.range.last());
        !table.totals
            && top.row() < first.row()
            && last.row() <= bottom.row()
            && top.column() <= first.column()
            && last.column() <= bottom.column()
    })
}
