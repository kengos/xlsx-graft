//! The package edit of a `save`: when the session wrote a value to a worksheet
//! the workbook had, the workbook is read for the pivot cache definitions
//! (before the package is given to the edit), the sheet ops are applied, then
//! the parts of the tables added are added (after the sheet ops, which add the
//! worksheets of the sheets added, and before the worksheets are written, which
//! name the parts by the `Id`s of their relationships), then the edits of the
//! worksheets the workbook had (the sheet ops first, as the engine's
//! `SheetEdit::apply` asks), the parts of the tables of those worksheets that
//! follow the rows written are changed (after the sheet ops, which may write
//! the formulas of the same parts again), the cached values of the formulas of
//! the worksheets that are to have them removed are removed (after the
//! worksheet edits, which hold the same parts), the cell formats the ops used
//! are written into the styles part, the pivot cache definitions whose data is
//! on a worksheet that the session wrote a value to are set to be refreshed
//! when the workbook is opened (after the sheet ops, which rewrite the `sheet`
//! of their `worksheetSource`), the metadata of the dynamic arrays is added,
//! then the dates of the core properties are set.

mod tables;

use super::super::book::Edits;
use super::super::op::Properties;
use super::super::stop::Stop;
use super::super::styles::Styles;
use super::super::tables::TableToAdd;
use super::dates::{refusal, set_dates};
use std::io::{Read, Seek};
use tables::{add_tables, change_tables};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Package, PartName};
use xlsx_graft_write::metadata::DynamicArray;
use xlsx_graft_write::pivot::PivotRefresh;
use xlsx_graft_write::sheet::{CachedValues, SheetEdit};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{PackageEdit, WriteError, WriteLimits};

/// The package edit that `edits`, the cell formats of `styles` and the dates
/// `properties` make, for the `save` on line `line`.
///
/// # Errors
///
/// `Stop::Refused` at the line `line` when the workbook refuses the dates of
/// `properties`; `Stop::Failed` for an error of the reading of the workbook for
/// its pivot cache definitions, the sheet ops, the parts of the tables, the
/// worksheet edits, the changes to the tables, the removal of the cached
/// values, the styles part, the pivot cache definitions or the metadata part.
/// When more than one step fails, the error returned is that of the first in
/// this order: the reading of the workbook, the sheet ops, the parts of the
/// tables, the worksheet edits, the changes to the tables, the cached values,
/// the styles part, the pivot cache definitions, the metadata, the dates. A
/// workbook that `PivotRefresh::open` cannot read whole is not an error: no
/// cache is set and the diagnostic of the reading is not reported, in the same
/// way as the session does not report the findings of the workbook it opened
/// (`names_without_sheet_ops`).
pub(super) fn edited<R: Read + Seek>(
    edits: Edits<R>,
    styles: Styles,
    properties: Properties,
    line: u64,
    limits: &WriteLimits,
) -> Result<PackageEdit<'static, R>, Stop> {
    let Edits {
        mut package,
        structure,
        tables,
        mut sheet_edits,
        table_changes,
        cached,
        refreshed,
        arrays,
    } = edits;
    let pivots = open_pivots(&mut package, &refreshed, limits).map_err(Stop::from)?;
    let mut edit = PackageEdit::new(package);
    apply_structure(structure, tables, &mut sheet_edits, &mut edit)?;
    let failed = apply_sheets(sheet_edits, &mut edit)
        .err()
        .or_else(|| change_tables(table_changes, &mut edit, limits).err())
        .or_else(|| apply_cached(&cached, &mut edit, limits).err())
        .or_else(|| styles.write(&mut edit).err())
        .or_else(|| apply_pivots(pivots, &mut edit, &refreshed).err())
        .or_else(|| apply_arrays(arrays, &mut edit).err())
        .map(Stop::from);
    let stop = failed.or_else(|| {
        let refused = set_dates(&mut edit, properties, limits);
        refused.map(|error| refusal(error, line))
    });
    stop.map_or(Ok(edit), Err)
}

/// Applies the sheet ops `structure` holds to `edit` and adds the parts of
/// `tables`, when an op opened the structure.
///
/// # Errors
///
/// The error of the sheet ops, then what [`add_tables`] says; an `io` failure
/// for a table when no op opened the structure, which an `addTable` op does.
fn apply_structure<R: Read + Seek>(
    structure: Option<StructureEdit<'static>>,
    tables: Vec<TableToAdd>,
    sheet_edits: &mut [SheetEdit],
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), Stop> {
    let Some(structure) = structure else {
        return tables.first().map_or(Ok(()), |table| {
            let name = &table.placed.table.name;
            Err(Stop::io(format!(
                "the structure of the workbook of table {name} is missing"
            )))
        });
    };
    let parts = structure.table_parts();
    let report = structure.apply(edit)?;
    add_tables(tables, parts, &report, sheet_edits, edit)
}

/// Applies the edits `sheet_edits` of the worksheets the workbook had to
/// `edit`, in their order, after the sheet ops.
fn apply_sheets<R: Read + Seek>(
    sheet_edits: Vec<SheetEdit>,
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), WriteError> {
    sheet_edits
        .into_iter()
        .try_for_each(|sheet_edit| sheet_edit.apply(edit))
}

/// Has `edit` remove the cached values of the formulas of the worksheets
/// `cached`, after the edits of those worksheets.
fn apply_cached<R: Read + Seek>(
    cached: &[PartName],
    edit: &mut PackageEdit<'static, R>,
    limits: &WriteLimits,
) -> Result<(), WriteError> {
    let rewriter = CachedValues::new(*limits);
    cached
        .iter()
        .try_for_each(|name| edit.replace(name, Box::new(rewriter)))
}

/// The reading of the workbook of `package` for its pivot cache definitions,
/// when `refreshed` (the worksheets that the session wrote a value to) is not empty;
/// `None` when it is empty, or the workbook cannot be read whole.
fn open_pivots<R: Read + Seek>(
    package: &mut Package<R>,
    refreshed: &[PartName],
    limits: &WriteLimits,
) -> Result<Option<PivotRefresh>, WriteError> {
    if refreshed.is_empty() {
        return Ok(None);
    }
    PivotRefresh::open(package, limits, &mut Diagnostics::new())
}

/// Has `edit` set the pivot cache definitions whose data is on the worksheets
/// `refreshed` to be refreshed when the workbook is opened, after the sheet
/// ops and the worksheet edits.
fn apply_pivots<R: Read + Seek>(
    pivots: Option<PivotRefresh>,
    edit: &mut PackageEdit<'static, R>,
    refreshed: &[PartName],
) -> Result<(), WriteError> {
    pivots.map_or(Ok(()), |pivots| pivots.apply(edit, refreshed).map(drop))
}

/// Gives `edit` the metadata part of the dynamic arrays, when a formula used
/// it.
fn apply_arrays<R: Read + Seek>(
    arrays: Option<DynamicArray>,
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), WriteError> {
    arrays.map_or(Ok(()), |arrays| arrays.apply(edit))
}

#[cfg(test)]
mod tests;
