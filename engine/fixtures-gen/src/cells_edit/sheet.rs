//! The edits `cells-edit` makes to the first sheet of each workbook.

use super::scan::{Scan, WANTED, overlap};
use crate::repack::Refusal;
use xlsx_graft_cell::{CellRef, CellValue, Date, DateSystem, ErrorValue};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_write::sheet::{CellRange, SheetEdit};
use xlsx_graft_write::{Row, RowCell, RowsWriter};

/// The range merged, and the cell of it that gets a string before its values
/// are cleared (its top-right cell), then the range merged when `merge`
/// refuses `AA1000:AB1001` (the sheet has a merged range or a table over a
/// cell of `AA1000:AB1001`), far from the cells and tables the workbooks of
/// `fixtures/` have.
pub(super) const MERGES: [(&str, &str); 2] =
    [("AA1000:AB1001", "AB1000"), ("AD3000:AE3001", "AE3000")];

/// The cells, in a row and columns the workbooks of `fixtures/` leave empty,
/// that get the values of [`far`], in order.
pub(super) const FAR: [&str; 5] = ["AA2000", "AB2000", "AC2000", "AD2000", "AE2000"];

/// The note for a sheet whose tables are not known (a table part cannot be
/// read, or its relationships are not all known): no value and no cell format
/// 0 is written over a cell the sheet has, and no merged range the sheet
/// already had is cleared, since which cells are in a table's range is not
/// known. The merge the command makes is still cleared.
const UNKNOWN_TABLES: &str = "wrote no value or cell format 0 over the cells of the sheet and cleared no merged range the sheet already had: a table part of the sheet cannot be read, or its relationships are not all known";

/// The date every date value is.
const DATE: &str = "2024-01-01";

/// The values written over the cells the sheet has, in order.
fn over(date: Date) -> [CellValue<'static>; 5] {
    [
        CellValue::Number(2.5),
        CellValue::String("graft"),
        CellValue::Date(date),
        CellValue::Bool(true),
        CellValue::Error(ErrorValue::DivZero),
    ]
}

/// The values written in [`FAR`], in order.
fn far(date: Date) -> [CellValue<'static>; 5] {
    [
        CellValue::Number(1.5),
        CellValue::String("text"),
        CellValue::Bool(true),
        CellValue::Error(ErrorValue::DivZero),
        CellValue::Date(date),
    ]
}

/// Writes `value` in `at`, with the cell format the cell has.
fn put(
    edit: &mut SheetEdit,
    at: &str,
    value: &CellValue<'_>,
    system: DateSystem,
) -> Result<(), Refusal> {
    let _ = edit.set_cell(CellRef::parse(at)?, value, None, system)?;
    Ok(())
}

/// Makes the edits on `edit`, the first sheet's, as `found` says the sheet
/// is, in the date system `system`. The notes say which edits were not made as
/// the module says: the tables of the sheet are not known, fewer than five
/// cells to write over, no cell format 0 because A1 is in a table, and a merge
/// that was refused at the first range or at both.
///
/// # Errors
///
/// A [`Refusal`] for the error of a call, or of a value, a cell or a range
/// that is not one, which the values this module passes do not give.
pub(super) fn edit(
    edit: &mut SheetEdit,
    found: &Scan,
    system: DateSystem,
) -> Result<Vec<String>, Refusal> {
    let date = Date::from_iso(DATE)?;
    let mut notes = Vec::new();
    let values = over(date);
    for (at, value) in found.values.iter().zip(&values) {
        let _ = edit.set_cell(*at, value, None, system)?;
    }
    if !found.tables_known() {
        notes.push(UNKNOWN_TABLES.to_owned());
    } else if found.values.len() < WANTED - 1 {
        let count = found.values.len();
        notes.push(format!(
            "wrote values over {count} cells of the sheet, not {}: it has no more cells that hold a value, no formula and are not in the range of an array formula, a data table or a table",
            WANTED - 1
        ));
    }
    let a1 = CellRef::parse("A1")?;
    let styled = found.values.get(WANTED - 1).copied().unwrap_or(a1);
    let styled = (!found.touches_tables(CellRange::new(styled, styled))).then_some(styled);
    if let Some(at) = styled {
        edit.set_cell_style(at, 0)?;
    } else if found.tables_known() {
        notes.push("did not write the cell format 0: A1 is in the range of a table".to_owned());
    }
    for (at, value) in FAR.into_iter().zip(&far(date)) {
        put(edit, at, value, system)?;
    }
    edit.set_row_height(500, Some(24.0))?;
    put(edit, "AA500", &CellValue::Integer(500), system)?;
    notes.extend(merge_and_clear(edit, system)?);
    let written: Vec<CellRef> = found.values.iter().copied().chain(styled).collect();
    clear_the_sheets_merges(edit, found, &written)?;
    append(edit, date, system)?;
    Ok(notes)
}

/// Merges the first of [`MERGES`] that the sheet allows, writes a string in
/// its cell and clears the values of the range. The notes say which was
/// refused.
fn merge_and_clear(edit: &mut SheetEdit, system: DateSystem) -> Result<Vec<String>, Refusal> {
    let mut refused = Vec::new();
    for (text, hidden) in MERGES {
        let range = CellRange::parse(text)?;
        match edit.merge(range) {
            Ok(()) => {
                put(edit, hidden, &CellValue::String("hidden"), system)?;
                edit.clear_merged_values(range)?;
                let note = format!("merged {text}, not {}", refused.join(", "));
                return Ok((!refused.is_empty()).then_some(note).into_iter().collect());
            }
            Err(error) => refused.push(format!("{text} ({error})")),
        }
    }
    Ok(vec![format!("merged no range: {}", refused.join(", "))])
}

/// Clears the values of each merged range of the sheet that holds no cell
/// that has a formula, is in the range of an array formula or a data table,
/// or was written to, and shares no cell with a table: a value is never
/// written over a formula's cell, and the cells written are the ones the
/// output is to show.
fn clear_the_sheets_merges(
    edit: &mut SheetEdit,
    found: &Scan,
    written: &[CellRef],
) -> Result<(), Refusal> {
    let one = |at: &CellRef| CellRange::new(*at, *at);
    for range in &found.merges {
        let holds = |cells: &[CellRef]| cells.iter().any(|at| overlap(*range, one(at)));
        let owned = found.owned.iter().any(|owned| overlap(*range, *owned));
        let table = found.touches_tables(*range);
        if !holds(&found.formulas) && !owned && !holds(written) && !table {
            edit.clear_merged_values(*range)?;
        }
    }
    Ok(())
}

/// Appends a number, a string and a date, each in the first column of a row
/// of its own, from two rows after the last row of the sheet.
fn append(edit: &mut SheetEdit, date: Date, system: DateSystem) -> Result<(), Refusal> {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, system);
    let values = [
        CellValue::Number(3.5),
        CellValue::String("appended"),
        CellValue::Date(date),
    ];
    for (row, value) in (edit.last_row() + 2..).zip(values) {
        writer.push(&Row::new(row, &[RowCell::new(1, None, value)]))?;
    }
    edit.append_rows(writer.finish()?)?;
    Ok(())
}
