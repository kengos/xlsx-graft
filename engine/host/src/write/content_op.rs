//! [`Content`]: the ops that write the content of a sheet the session added,
//! read from their JSON by [`read`]: `rows`, `cell`, `merge`, `columnWidth`,
//! `freezePanes` and `protectSheet`. Each names its `sheet`.
//!
//! `merge`, `columnWidth`, `freezePanes` and `protectSheet` are read whole:
//! the keys the op does not take are reported first, the first in byte order
//! of the key names; then each key it takes, in the order the engine checks
//! them. `rows` is read only as far as its `sheet` (the first pass over its
//! line, which builds no JSON value, finds it), and `cell` as far as its
//! `sheet`, `at` and `replaceFormat`; the keys of the op that are left (the
//! rows and the columns of a `rows` op, the value, the type tag and the
//! `style` of a `cell` op) are checked when the op is applied, since a style
//! name in them is looked up in the styles the session holds. So a key that a
//! `cell` or `rows` op does not take is reported as `unknown_key` after the
//! faults of the keys read here: `{"op":"cell","sheet":"S","at":"ZZZ0",
//! "bogus":1}` is `not_cell_reference`.

mod cell;
mod protect;

use super::fields::{Object, OpFault};
use super::op::Raw;
use super::skeleton::Field;
use serde_json::Value;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetError, SheetProtection};

pub(super) use cell::CellOp;

/// A content op and the sheet it is for, as the op names it.
pub(super) struct Content {
    pub(super) sheet: String,
    pub(super) op: ContentOp,
}

/// An op that writes the content of a sheet.
pub(super) enum ContentOp {
    /// `rows`: the bytes of the line, which hold the `op`, the `sheet`, and
    /// the batch of rows, `rows` and `columns`; they are read as the op is
    /// applied, one row at a time.
    Rows(Vec<u8>),
    /// `cell`.
    Cell(CellOp),
    /// `merge`: the range, and whether the values it covers are to be cleared.
    Merge {
        range: CellRange,
        clear_values: bool,
    },
    /// `columnWidth`: the columns `first` to `last` have the width, or no
    /// width of their own (`None`, written `null`).
    ColumnWidth {
        first: u16,
        last: u16,
        width: Option<f64>,
    },
    /// `freezePanes`.
    Freeze(FrozenPanes),
    /// `protectSheet`.
    Protect(SheetProtection),
}

/// The greatest number of rows and of columns that are frozen.
const MAX_FROZEN_ROWS: &str = "0 to 1048575";
const MAX_FROZEN_COLUMNS: &str = "0 to 16383";

/// The content op `raw` is, with the JSON of its rows or its cell taken out of
/// `raw`: `None` when its name is not one of them. `salt` gives the 16 bytes
/// of a protection's salt when the op gives a password and no salt.
pub(super) fn read(
    raw: &mut Raw,
    salt: &mut dyn FnMut() -> [u8; 16],
) -> Result<Option<Content>, OpFault> {
    let content = match raw.name.as_str() {
        "rows" => rows(raw)?,
        "cell" => cell::read(&mut raw.value)?,
        "merge" => keyed(&raw.value, &["op", "sheet", "range", "clearValues"], merge)?,
        "columnWidth" => keyed(&raw.value, &["op", "sheet", "columns", "width"], width)?,
        "freezePanes" => keyed(&raw.value, &["op", "sheet", "rows", "columns"], freeze)?,
        "protectSheet" => {
            let keys = ["op", "sheet", "password", "salt", "spinCount", "allow"];
            keyed(&raw.value, &keys, |root| protect::read(root, salt))?
        }
        _ => return Ok(None),
    };
    Ok(Some(content))
}

/// The string `key` holds, which the op needs.
pub(super) fn text<'v>(root: &Object<'v>, key: &str) -> Result<&'v str, OpFault> {
    root.need(key, root.string(key)?)
}

/// The op whose keys are `keys`, its `sheet` and what `read` makes of the rest.
fn keyed(
    value: &Value,
    keys: &[&str],
    read: impl FnOnce(&Object<'_>) -> Result<ContentOp, OpFault>,
) -> Result<Content, OpFault> {
    let root = Object::root(value)?;
    root.only(keys)?;
    let sheet = text(&root, "sheet")?.to_owned();
    Ok(Content {
        sheet,
        op: read(&root)?,
    })
}

/// A `rows` op: its `sheet`, and its line, whose keys the batch checks.
fn rows(raw: &mut Raw) -> Result<Content, OpFault> {
    let line = raw.rows.take().unwrap_or_default();
    let sheet = match line.sheet {
        Some(Field::Str(sheet)) => sheet,
        Some(Field::Other) => return Err(OpFault::at(OpReason::WrongType, "/sheet", "a string")),
        None => return Err(OpFault::at(OpReason::Required, "", "sheet")),
    };
    Ok(Content {
        sheet,
        op: ContentOp::Rows(line.bytes),
    })
}

/// `merge`.
fn merge(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let pointer = root.child("range");
    let range = text(root, "range")?;
    let range =
        CellRange::parse(range).map_err(|_| OpFault::at(OpReason::NotRange, &pointer, ""))?;
    if range.is_single_cell() {
        return Err(OpFault::at(OpReason::SingleCellRange, &pointer, ""));
    }
    let clear_values = root.boolean("clearValues")?.unwrap_or(false);
    Ok(ContentOp::Merge {
        range,
        clear_values,
    })
}

/// `columnWidth`.
fn width(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    let pointer = root.child("columns");
    let (first, last) = columns(text(root, "columns")?)
        .ok_or_else(|| OpFault::at(OpReason::NotColumns, &pointer, ""))?;
    let width = match root.need("width", root.get("width"))? {
        Value::Null => None,
        other => Some(number(root, other)?),
    };
    Ok(ContentOp::ColumnWidth { first, last, width })
}

/// The width `value` is: a number from 0 to 255.
fn number(root: &Object<'_>, value: &Value) -> Result<f64, OpFault> {
    let pointer = root.child("width");
    let number = value
        .as_f64()
        .ok_or_else(|| OpFault::at(OpReason::WrongType, &pointer, "a number or null"))?;
    if (0.0..=255.0).contains(&number) {
        Ok(number)
    } else {
        Err(OpFault::at(OpReason::OutOfRange, &pointer, "0 to 255"))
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
fn freeze(root: &Object<'_>) -> Result<ContentOp, OpFault> {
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

#[cfg(test)]
mod tests;
