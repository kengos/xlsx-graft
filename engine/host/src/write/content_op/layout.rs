//! The layout ops read from their JSON: `merge`, `unmerge`, `columnWidth`,
//! `rowHeight`, `freezePanes`, `autoFilter` and `unprotectSheet` (`protectSheet` is in
//! `protect.rs`).

use super::{ContentOp, text};
use crate::write::fields::{Object, OpFault};
use serde_json::Value;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetError};

/// The rows and the columns that may be frozen, as the hint of the fault.
const MAX_FROZEN_ROWS: &str = "0 to 1048575";
const MAX_FROZEN_COLUMNS: &str = "0 to 16383";

/// The `range` of `merge` and `unmerge`: a range of more than one cell.
fn range(root: &Object<'_>) -> Result<CellRange, OpFault> {
    range_of(root, text(root, "range")?)
}

/// The range of more than one cell that `text`, the value of `range`, is.
fn range_of(root: &Object<'_>, text: &str) -> Result<CellRange, OpFault> {
    let pointer = root.child("range");
    let range =
        CellRange::parse(text).map_err(|_| OpFault::at(OpReason::NotRange, &pointer, ""))?;
    if range.is_single_cell() {
        return Err(OpFault::at(OpReason::SingleCellRange, &pointer, ""));
    }
    Ok(range)
}

/// `merge`.
pub(super) fn merge(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let range = range(root)?;
    let clear_values = root.boolean("clearValues")?.unwrap_or(false);
    Ok(ContentOp::Merge {
        range,
        clear_values,
    })
}

/// `unmerge`.
pub(super) fn unmerge(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    range(root).map(ContentOp::Unmerge)
}

/// `autoFilter`: a range as `merge` takes it, or `null`.
pub(super) fn auto_filter(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let range = match root.need("range", root.get("range"))? {
        Value::Null => None,
        Value::String(text) => Some(range_of(root, text)?),
        _ => {
            let pointer = root.child("range");
            return Err(OpFault::at(
                OpReason::WrongType,
                &pointer,
                "a string or null",
            ));
        }
    };
    Ok(ContentOp::AutoFilter(range))
}

/// `unprotectSheet`.
pub(super) fn unprotect(_: &Object<'_>) -> Result<ContentOp, OpFault> {
    Ok(ContentOp::Unprotect)
}

/// `columnWidth`.
pub(super) fn width(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let pointer = root.child("columns");
    let (first, last) = columns(text(root, "columns")?)
        .ok_or_else(|| OpFault::at(OpReason::NotColumns, &pointer, ""))?;
    let width = match root.need("width", root.get("width"))? {
        Value::Null => None,
        other => Some(number(root, "width", other, 255.0)?),
    };
    Ok(ContentOp::ColumnWidth { first, last, width })
}

/// `rowHeight`: the row from 1 to 1,048,576, and a height from 0 to 409 or
/// `null`.
pub(super) fn row_height(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let row = root.need("row", root.whole("row")?)?;
    let row = u32::try_from(row)
        .ok()
        .filter(|row| (1..=CellRef::MAX_ROW).contains(row))
        .ok_or_else(|| OpFault::at(OpReason::OutOfRange, &root.child("row"), "1 to 1048576"))?;
    let height = match root.need("height", root.get("height"))? {
        Value::Null => None,
        other => Some(number(root, "height", other, 409.0)?),
    };
    Ok(ContentOp::RowHeight { row, height })
}

/// The number `value` of `key` is, from 0 to `most`.
fn number(root: &Object<'_>, key: &str, value: &Value, most: f64) -> Result<f64, OpFault> {
    let pointer = root.child(key);
    let number = value
        .as_f64()
        .ok_or_else(|| OpFault::at(OpReason::WrongType, &pointer, "a number or null"))?;
    if (0.0..=most).contains(&number) {
        Ok(number)
    } else {
        let hint = format!("0 to {most}");
        Err(OpFault::at(OpReason::OutOfRange, &pointer, &hint))
    }
}

/// The columns `first` and `last` (in either order) that `B` or `B:D` name.
fn columns(text: &str) -> Option<(u16, u16)> {
    match text.split_once(':') {
        Some((a, b)) => {
            let (a, b) = (column(a)?, column(b)?);
            Some((a.min(b), a.max(b)))
        }
        None => column(text).map(|only| (only, only)),
    }
}

/// The column that the letters `text` name.
fn column(text: &str) -> Option<u16> {
    let letters = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphabetic());
    let cell = letters.then(|| CellRef::parse(&format!("{text}1")));
    cell?.ok().map(CellRef::column)
}

/// `freezePanes`: the rows and the columns left out are 0, and 0 and 0 freeze
/// nothing.
pub(super) fn freeze(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let range = |key: &str, hint: &str| OpFault::at(OpReason::OutOfRange, &root.child(key), hint);
    let rows = root.whole("rows")?.unwrap_or(0);
    let rows = u32::try_from(rows).map_err(|_| range("rows", MAX_FROZEN_ROWS))?;
    let columns = root.whole("columns")?.unwrap_or(0);
    let columns = u16::try_from(columns).map_err(|_| range("columns", MAX_FROZEN_COLUMNS))?;
    let panes = FrozenPanes::new(rows, columns).map_err(|error| match error {
        SheetError::FreezeRange { rows, .. } if rows > CellRef::MAX_ROW - 1 => {
            range("rows", MAX_FROZEN_ROWS)
        }
        _ => range("columns", MAX_FROZEN_COLUMNS),
    })?;
    Ok(ContentOp::Freeze(panes))
}
