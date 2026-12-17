//! `cell`: one cell of a sheet, at `at`. On a sheet the session added it is
//! written after the rows and the cells the sheet has; on a sheet the workbook
//! had, as `existing/cells.rs` says.

use super::super::fields::{Object, OpFault};
use super::{Content, ContentOp, text};
use serde_json::Value;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason;

/// The keys `cell::read` removes from a `cell` op before the remaining keys are decoded as a
/// tagged cell.
pub(in crate::write) const CELL_KEYS: &[&str] = &["op", "sheet", "at", "replaceFormat"];

/// A `cell` op: where the cell is, and the JSON of its value.
pub(in super::super) struct CellOp {
    pub(in super::super) at: CellRef,
    /// `replaceFormat` was given as `true`.
    pub(in super::super) replace_format: bool,
    /// The cell as a tagged cell of a row is written (`value` or another tag,
    /// and `style`): the op's JSON without `op`, `sheet`, `at` and
    /// `replaceFormat`. It has at least one key.
    pub(in super::super) tagged: Value,
}

/// The `cell` op `value` is, with the cell's JSON taken out of `value`.
pub(super) fn read(value: &mut Value) -> Result<Content, OpFault> {
    let root = Object::root(value)?;
    let sheet = text(&root, "sheet")?.to_owned();
    let at = text(&root, "at")?;
    let at = CellRef::parse(at)
        .map_err(|_| OpFault::at(OpReason::NotCellReference, &root.child("at"), ""))?;
    let replace_format = root.boolean("replaceFormat")?.unwrap_or(false);
    value.as_object_mut().into_iter().for_each(|map| {
        for key in CELL_KEYS.iter().copied() {
            map.remove(key);
        }
    });
    let tagged = std::mem::take(value);
    if tagged.as_object().is_some_and(serde_json::Map::is_empty) {
        return Err(OpFault::at(OpReason::Required, "", "value"));
    }
    Ok(Content {
        sheet,
        op: ContentOp::Cell(CellOp {
            at,
            replace_format,
            tagged,
        }),
    })
}
