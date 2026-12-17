//! [`SheetOp`]: the ops that change the sheets and the defined names of the
//! workbook, read from their JSON by [`read`].
//!
//! Positions are written counted from 1 and kept as written: the workbook
//! converts them, and refuses 0 and a position past the sheets.

use super::fields::{Object, OpFault};
use super::op::Raw;
use xlsx_graft_write::structure::model::SheetState;

/// The keys an `addSheet` op takes.
pub(in crate::write) const ADD_SHEET_KEYS: &[&str] = &["op", "name", "position"];

/// The keys a `renameSheet` op takes.
pub(in crate::write) const RENAME_SHEET_KEYS: &[&str] = &["op", "sheet", "name"];

/// The keys a `deleteSheet` op takes.
pub(in crate::write) const DELETE_SHEET_KEYS: &[&str] = &["op", "sheet"];

/// The keys a `moveSheet` op takes.
pub(in crate::write) const MOVE_SHEET_KEYS: &[&str] = &["op", "sheet", "position"];

/// The keys a `setSheetState` op takes.
pub(in crate::write) const SET_SHEET_STATE_KEYS: &[&str] = &["op", "sheet", "state"];

/// The keys an `activateSheet` op takes.
pub(in crate::write) const ACTIVATE_SHEET_KEYS: &[&str] = &["op", "sheet"];

/// The keys a `setDefinedName` op takes.
pub(in crate::write) const SET_DEFINED_NAME_KEYS: &[&str] = &["op", "name", "formula", "scope"];

/// The keys a `removeDefinedName` op takes.
pub(in crate::write) const REMOVE_DEFINED_NAME_KEYS: &[&str] = &["op", "name", "scope"];

/// What `state` of `setSheetState` may be, as written.
pub(in crate::write) const STATES: [(&str, SheetState); 3] = [
    ("visible", SheetState::Visible),
    ("hidden", SheetState::Hidden),
    ("veryHidden", SheetState::VeryHidden),
];

/// An op on the sheets or the defined names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SheetOp {
    /// `addSheet`: a sheet named `name`, at `position` or last.
    Add { name: String, position: Option<u64> },
    /// `renameSheet`: the sheet `sheet` is named `name`.
    Rename { sheet: String, name: String },
    /// `deleteSheet`.
    Delete { sheet: String },
    /// `moveSheet`: the sheet `sheet` goes to `position`.
    Move { sheet: String, position: u64 },
    /// `setSheetState`.
    SetState { sheet: String, state: SheetState },
    /// `activateSheet`.
    Activate { sheet: String },
    /// `setDefinedName`: `name` is `formula`, scoped to the sheet `scope`
    /// (the workbook when `None`).
    SetName {
        name: String,
        formula: String,
        scope: Option<String>,
    },
    /// `removeDefinedName`.
    RemoveName { name: String, scope: Option<String> },
}

impl SheetOp {
    /// The name the op is written with.
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Add { .. } => "addSheet",
            Self::Rename { .. } => "renameSheet",
            Self::Delete { .. } => "deleteSheet",
            Self::Move { .. } => "moveSheet",
            Self::SetState { .. } => "setSheetState",
            Self::Activate { .. } => "activateSheet",
            Self::SetName { .. } => "setDefinedName",
            Self::RemoveName { .. } => "removeDefinedName",
        }
    }

    /// The position the op gives, as written.
    pub(super) fn position(&self) -> Option<u64> {
        match self {
            Self::Add { position, .. } => *position,
            Self::Move { position, .. } => Some(*position),
            _ => None,
        }
    }
}

/// The sheet op `raw` is: `None` when its name is not one of them.
pub(super) fn read(raw: &Raw) -> Result<Option<SheetOp>, OpFault> {
    let root = Object::root(&raw.value)?;
    let op = match raw.name.as_str() {
        "addSheet" => {
            root.only(ADD_SHEET_KEYS)?;
            SheetOp::Add {
                name: text(&root, "name")?,
                position: root.whole("position")?,
            }
        }
        "renameSheet" => {
            root.only(RENAME_SHEET_KEYS)?;
            SheetOp::Rename {
                sheet: text(&root, "sheet")?,
                name: text(&root, "name")?,
            }
        }
        "deleteSheet" => {
            root.only(DELETE_SHEET_KEYS)?;
            SheetOp::Delete {
                sheet: text(&root, "sheet")?,
            }
        }
        "moveSheet" => {
            root.only(MOVE_SHEET_KEYS)?;
            let sheet = text(&root, "sheet")?;
            let position = root.need("position", root.whole("position")?)?;
            SheetOp::Move { sheet, position }
        }
        "setSheetState" => {
            root.only(SET_SHEET_STATE_KEYS)?;
            let sheet = text(&root, "sheet")?;
            let state = root.need("state", root.enumerated("state", &STATES)?)?;
            SheetOp::SetState { sheet, state }
        }
        "activateSheet" => {
            root.only(ACTIVATE_SHEET_KEYS)?;
            SheetOp::Activate {
                sheet: text(&root, "sheet")?,
            }
        }
        "setDefinedName" => {
            root.only(SET_DEFINED_NAME_KEYS)?;
            SheetOp::SetName {
                name: text(&root, "name")?,
                formula: text(&root, "formula")?,
                scope: root.string("scope")?.map(str::to_owned),
            }
        }
        "removeDefinedName" => {
            root.only(REMOVE_DEFINED_NAME_KEYS)?;
            SheetOp::RemoveName {
                name: text(&root, "name")?,
                scope: root.string("scope")?.map(str::to_owned),
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// The string `key` holds, which the op needs.
fn text(root: &Object<'_>, key: &str) -> Result<String, OpFault> {
    Ok(root.need(key, root.string(key)?)?.to_owned())
}

#[cfg(test)]
mod tests;
