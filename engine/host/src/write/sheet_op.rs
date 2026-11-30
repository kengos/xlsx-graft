//! [`SheetOp`]: the ops that change the sheets and the defined names of the
//! workbook, read from their JSON by [`read`].
//!
//! Positions are written counted from 1 and kept as written: the workbook
//! converts them, and refuses 0 and a position past the sheets.

use super::fields::{Object, OpFault};
use super::op::Raw;
use xlsx_graft_write::structure::model::SheetState;

/// What `state` of `setSheetState` may be, as written.
const STATES: [(&str, SheetState); 3] = [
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
            root.only(&["op", "name", "position"])?;
            SheetOp::Add {
                name: text(&root, "name")?,
                position: root.whole("position")?,
            }
        }
        "renameSheet" => {
            root.only(&["op", "sheet", "name"])?;
            SheetOp::Rename {
                sheet: text(&root, "sheet")?,
                name: text(&root, "name")?,
            }
        }
        "deleteSheet" => {
            root.only(&["op", "sheet"])?;
            SheetOp::Delete {
                sheet: text(&root, "sheet")?,
            }
        }
        "moveSheet" => {
            root.only(&["op", "sheet", "position"])?;
            let sheet = text(&root, "sheet")?;
            let position = root.need("position", root.whole("position")?)?;
            SheetOp::Move { sheet, position }
        }
        "setSheetState" => {
            root.only(&["op", "sheet", "state"])?;
            let sheet = text(&root, "sheet")?;
            let state = root.need("state", root.enumerated("state", &STATES)?)?;
            SheetOp::SetState { sheet, state }
        }
        "activateSheet" => {
            root.only(&["op", "sheet"])?;
            SheetOp::Activate {
                sheet: text(&root, "sheet")?,
            }
        }
        "setDefinedName" => {
            root.only(&["op", "name", "formula", "scope"])?;
            SheetOp::SetName {
                name: text(&root, "name")?,
                formula: text(&root, "formula")?,
                scope: root.string("scope")?.map(str::to_owned),
            }
        }
        "removeDefinedName" => {
            root.only(&["op", "name", "scope"])?;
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
