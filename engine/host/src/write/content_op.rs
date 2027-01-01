//! [`Content`]: the ops that write the content of a sheet, read from their
//! JSON by [`read`]: `rows`, `appendRows`, `replaceRows`, `cell`, `merge`,
//! `unmerge`, `columnWidth`, `rowHeight`, `freezePanes`, `autoFilter`,
//! `addTable`, `hyperlink`, `note`, `protectSheet` and `unprotectSheet`. Each names its
//! `sheet`.
//!
//! The ops other than `rows`, `appendRows`, `replaceRows` and `cell` are read
//! whole: the keys the op does not take are reported first, the first in byte
//! order of the key names; then each key it takes, in the order the engine
//! checks them. `rows`, `appendRows` and `replaceRows` (which take the same
//! keys) are read only as far as their `sheet` (the first pass over the line,
//! which builds no JSON value, finds it), and `cell` as far as its `sheet`,
//! `at` and `replaceFormat`; the keys of the op that are left (the rows and
//! the columns of a `rows`, `appendRows` or `replaceRows` op, the value, the
//! type tag and the `style` of a `cell` op) are checked when the op is
//! applied, since a style name in them is looked up in the styles the session
//! holds. So a key that a `cell`, `rows`, `appendRows` or `replaceRows` op
//! does not take is reported as `unknown_key` after the faults of the keys
//! read here: `{"op":"cell","sheet":"S","at":"ZZZ0","bogus":1}` is
//! `not_cell_reference`.

mod cell;
mod hyperlink;
mod layout;
mod note;
mod plain_text;
mod protect;
mod table;

use super::fields::{Object, OpFault};
use super::op::Raw;
use super::skeleton::Field;
use serde_json::Value;
use std::io;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetProtection};

pub(super) use cell::CellOp;
pub(super) use hyperlink::{Destination, HyperlinkOp};
pub(super) use note::NoteOp;
pub(super) use table::TableOp;
// The keys of a `cell` op, of a `hyperlink` op's `target` and of a `protectSheet` op's `allow`, for the tests
// that compare them with the JSON Schema of the ops.
#[cfg(test)]
pub(in crate::write) use cell::CELL_KEYS;
#[cfg(test)]
pub(in crate::write) use hyperlink::TARGET_KEYS;
#[cfg(test)]
pub(in crate::write) use protect::ALLOW;

/// The keys a `merge` op takes.
pub(in crate::write) const MERGE_KEYS: &[&str] = &["op", "sheet", "range", "clearValues"];

/// The keys an `unmerge` op takes.
pub(in crate::write) const UNMERGE_KEYS: &[&str] = &["op", "sheet", "range"];

/// The keys a `columnWidth` op takes.
pub(in crate::write) const COLUMN_WIDTH_KEYS: &[&str] = &["op", "sheet", "columns", "width"];

/// The keys a `rowHeight` op takes.
pub(in crate::write) const ROW_HEIGHT_KEYS: &[&str] = &["op", "sheet", "row", "height"];

/// The keys a `freezePanes` op takes.
pub(in crate::write) const FREEZE_PANES_KEYS: &[&str] = &["op", "sheet", "rows", "columns"];

/// The keys an `autoFilter` op takes.
pub(in crate::write) const AUTO_FILTER_KEYS: &[&str] = &["op", "sheet", "range"];

/// The keys an `addTable` op takes.
pub(in crate::write) const ADD_TABLE_KEYS: &[&str] = &[
    "op",
    "sheet",
    "name",
    "at",
    "columns",
    "lastRow",
    "tableStyle",
    "filterButtons",
];

/// The keys a `hyperlink` op takes.
pub(in crate::write) const HYPERLINK_KEYS: &[&str] = &[
    "op",
    "sheet",
    "range",
    "url",
    "target",
    "definedName",
    "tooltip",
];

/// The keys a `note` op takes.
pub(in crate::write) const NOTE_KEYS: &[&str] = &["op", "sheet", "at", "text", "author"];

/// The keys an `unprotectSheet` op takes.
pub(in crate::write) const UNPROTECT_SHEET_KEYS: &[&str] = &["op", "sheet"];

/// The keys a `protectSheet` op takes.
pub(in crate::write) const PROTECT_SHEET_KEYS: &[&str] =
    &["op", "sheet", "password", "salt", "spinCount", "allow"];

/// Why a content op could not be read: a fault of the op, or the failure of
/// the source of the salt of a password.
pub(super) enum ContentFault {
    /// The op does not have the keys and values its name takes: an `op_invalid`.
    Op(OpFault),
    /// The salt source returned an error.
    Salt(io::Error),
}

impl From<OpFault> for ContentFault {
    fn from(fault: OpFault) -> Self {
        Self::Op(fault)
    }
}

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
    /// `appendRows`: the bytes of the line, as for `rows`.
    AppendRows(Vec<u8>),
    /// `replaceRows`: the bytes of the line, as for `rows`.
    ReplaceRows(Vec<u8>),
    /// `cell`.
    Cell(CellOp),
    /// `merge`: the range, and whether the values it covers are to be cleared.
    Merge {
        range: CellRange,
        clear_values: bool,
    },
    /// `unmerge`: the range whose merge is removed.
    Unmerge(CellRange),
    /// `columnWidth`: the columns `first` to `last` have the width, or no
    /// width of their own (`None`, written `null`).
    ColumnWidth {
        first: u16,
        last: u16,
        width: Option<f64>,
    },
    /// `rowHeight`: the row has the height in points, or none of its own
    /// (`None`, written `null`).
    RowHeight { row: u32, height: Option<f64> },
    /// `freezePanes`.
    Freeze(FrozenPanes),
    /// `autoFilter`: the range of the filter, or no filter (`None`, written
    /// `null`).
    AutoFilter(Option<CellRange>),
    /// `addTable`.
    AddTable(TableOp),
    /// `hyperlink`.
    Hyperlink(HyperlinkOp),
    /// `note`.
    Note(NoteOp),
    /// `protectSheet`.
    Protect(SheetProtection),
    /// `unprotectSheet`.
    Unprotect,
}

/// The content op `raw` is, with the JSON of its rows or its cell taken out of
/// `raw`: `None` when its name is not one of them. `salt` gives the 16 bytes
/// of a protection's salt when the op gives a password and no salt.
pub(super) fn read(
    raw: &mut Raw,
    salt: &mut dyn FnMut() -> io::Result<[u8; 16]>,
) -> Result<Option<Content>, ContentFault> {
    let content = match raw.name.as_str() {
        "rows" => rows(raw, ContentOp::Rows)?,
        "appendRows" => rows(raw, ContentOp::AppendRows)?,
        "replaceRows" => rows(raw, ContentOp::ReplaceRows)?,
        "cell" => cell::read(&mut raw.value)?,
        "merge" => keyed(&raw.value, MERGE_KEYS, layout::merge)?,
        "unmerge" => keyed(&raw.value, UNMERGE_KEYS, layout::unmerge)?,
        "columnWidth" => keyed(&raw.value, COLUMN_WIDTH_KEYS, layout::width)?,
        "rowHeight" => keyed(&raw.value, ROW_HEIGHT_KEYS, layout::row_height)?,
        "freezePanes" => keyed(&raw.value, FREEZE_PANES_KEYS, layout::freeze)?,
        "autoFilter" => keyed(&raw.value, AUTO_FILTER_KEYS, layout::auto_filter)?,
        "addTable" => keyed(&raw.value, ADD_TABLE_KEYS, table::add)?,
        "hyperlink" => keyed(&raw.value, HYPERLINK_KEYS, hyperlink::read)?,
        "note" => keyed(&raw.value, NOTE_KEYS, note::read)?,
        "unprotectSheet" => keyed(&raw.value, UNPROTECT_SHEET_KEYS, layout::unprotect)?,
        "protectSheet" => keyed(&raw.value, PROTECT_SHEET_KEYS, |root| {
            protect::read(root, salt)
        })?,
        _ => return Ok(None),
    };
    Ok(Some(content))
}

/// The string `key` holds, which the op needs.
pub(super) fn text<'v>(root: &Object<'v>, key: &str) -> Result<&'v str, OpFault> {
    root.need(key, root.string(key)?)
}

/// The cell that `at` names, which the op needs.
fn cell_at(root: &Object<'_>) -> Result<CellRef, OpFault> {
    let fault = |_| OpFault::at(OpReason::NotCellReference, &root.child("at"), "");
    CellRef::parse(text(root, "at")?).map_err(fault)
}

/// The op whose keys are `keys`, its `sheet` and what `read` makes of the rest.
fn keyed<E: Into<ContentFault>>(
    value: &Value,
    keys: &[&str],
    read: impl FnOnce(&Object<'_>) -> Result<ContentOp, E>,
) -> Result<Content, ContentFault> {
    let root = Object::root(value)?;
    root.only(keys)?;
    let sheet = text(&root, "sheet")?.to_owned();
    Ok(Content {
        sheet,
        op: read(&root).map_err(Into::into)?,
    })
}

/// A `rows`, `appendRows` or `replaceRows` op, whose line `make` wraps as the
/// `ContentOp`: its `sheet`, and its line, whose keys the batch checks.
fn rows(raw: &mut Raw, make: fn(Vec<u8>) -> ContentOp) -> Result<Content, OpFault> {
    let line = raw.rows.take().unwrap_or_default();
    let sheet = match line.sheet {
        Some(Field::Str(sheet)) => sheet,
        Some(Field::Other) => return Err(OpFault::at(OpReason::WrongType, "/sheet", "a string")),
        None => return Err(OpFault::at(OpReason::Required, "", "sheet")),
    };
    Ok(Content {
        sheet,
        op: make(line.bytes),
    })
}

#[cfg(test)]
mod tests;
