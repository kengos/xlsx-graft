//! The package edit of a `save`: the sheet ops are applied, then the edits of
//! the worksheets the workbook had (the sheet ops first, as the engine's
//! `SheetEdit::apply` asks), the cell formats the ops used are written into
//! the styles part, then the dates of the core properties are set.

use super::super::book::Edits;
use super::super::op::Properties;
use super::super::stop::Stop;
use super::super::styles::Styles;
use super::dates::{refusal, set_dates};
use std::io::{Read, Seek};
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{PackageEdit, WriteError, WriteLimits};

/// The package edit that `edits`, the cell formats of `styles` and the dates
/// `properties` make, for the `save` on line `line`.
///
/// # Errors
///
/// `Stop::Refused` at the line `line` when the workbook refuses the dates of
/// `properties`; `Stop::Failed` for an error of the sheet ops, the worksheet
/// edits or the styles part. When more than one step fails, the error
/// returned is that of the first in this order: the sheet ops, the worksheet
/// edits, the styles part, the dates.
pub(super) fn edited<R: Read + Seek>(
    edits: Edits<R>,
    styles: Styles,
    properties: Properties,
    line: u64,
    limits: &WriteLimits,
) -> Result<PackageEdit<'static, R>, Stop> {
    let Edits {
        package,
        structure,
        sheet_edits,
    } = edits;
    let mut edit = PackageEdit::new(package);
    let failed = apply_structure(structure, &mut edit)
        .err()
        .or_else(|| apply_sheets(sheet_edits, &mut edit).err())
        .or_else(|| styles.write(&mut edit).err())
        .map(Stop::from);
    let stop = failed.or_else(|| {
        let refused = set_dates(&mut edit, properties, limits);
        refused.map(|error| refusal(error, line))
    });
    stop.map_or(Ok(edit), Err)
}

/// Applies the sheet ops `structure` holds to `edit`, when a sheet op ran.
fn apply_structure<R: Read + Seek>(
    structure: Option<StructureEdit<'static>>,
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), WriteError> {
    structure.map_or(Ok(()), |structure| structure.apply(edit).map(drop))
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

#[cfg(test)]
mod tests;
