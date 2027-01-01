//! [`resolved`]: a `hyperlink` op whose destination is looked up in the
//! workbook as it is when the op is applied, or the refusal of it.

use super::size::of_link;
use super::{Goes, Link, parts};
use crate::write::content_op::{Destination, HyperlinkOp};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::structure::model::SheetKind;
use xlsx_graft_write::structure::{StructureEdit, StructureError, link_location};

/// The place in an op that is refused, the reason and the hint.
pub(in super::super) type Refused = (&'static str, OpRefusal, &'static str);

/// The link of `op` on the sheet `sheet` of `structure`, `None` when the
/// structure of the workbook was not opened: then nothing is found.
///
/// # Errors
///
/// - At `/target/sheet`, in this order: `sheet_missing`, `not_worksheet`, and
///   `sheet_name_invalid` for a name that holds a character no reference to a
///   sheet can have.
/// - At `/definedName`: `defined_name_missing` when neither the workbook nor the
///   sheet `sheet` has the name in its scope.
pub(in super::super) fn resolved(
    op: HyperlinkOp,
    sheet: &str,
    structure: Option<&StructureEdit<'_>>,
) -> Result<Link, Refused> {
    let (goes, location) = match op.to {
        Destination::Url(url) => {
            let location = parts(&url).1.map(str::to_owned);
            (Goes::Url(url), location)
        }
        Destination::Cells { sheet, range } => cells(&sheet, range, structure)?,
        Destination::Name(name) => {
            let found = |edit: &StructureEdit<'_>| edit.has_defined_name(&name, sheet);
            if !structure.is_some_and(|edit| found(edit).unwrap_or(false)) {
                return Err(("/definedName", OpRefusal::DefinedNameMissing, ""));
            }
            (Goes::Name(name.clone()), Some(name))
        }
    };
    let target = match &goes {
        Goes::Url(url) => parts(url).0,
        Goes::Cells(..) | Goes::Name(_) => "",
    };
    let bytes = of_link(target, location.iter().chain(&op.tooltip));
    Ok(Link {
        range: op.range,
        goes,
        tooltip: op.tooltip,
        bytes,
    })
}

/// Where a link to `range` of the sheet `sheet` goes, and its `location` while
/// the sheet has the name it has now.
///
/// # Errors
///
/// The refusals at `/target/sheet` of [`resolved`].
fn cells(
    sheet: &str,
    range: CellRange,
    structure: Option<&StructureEdit<'_>>,
) -> Result<(Goes, Option<String>), Refused> {
    let refused = |reason, hint| ("/target/sheet", reason, hint);
    let found = structure.map(|edit| (edit, edit.sheet_key(sheet)));
    let missing = |key: &Result<_, _>| matches!(key, Err(StructureError::SheetMissing { .. }));
    let Some((edit, key)) = found.filter(|(_, key)| !missing(key)) else {
        return Err(refused(OpRefusal::SheetMissing, ""));
    };
    let kind = edit.sheet_part(sheet).map(|(_, kind)| kind);
    if kind.is_some_and(|kind| kind != SheetKind::Worksheet) {
        return Err(refused(OpRefusal::NotWorksheet, ""));
    }
    let character = refused(OpRefusal::SheetNameInvalid, "character");
    let key = key.map_err(|_| character)?;
    let name = edit.sheet_name(key).unwrap_or(sheet);
    Ok((Goes::Cells(key, range), Some(link_location(name, range))))
}
