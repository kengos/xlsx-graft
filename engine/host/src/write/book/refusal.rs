//! [`Refusal`]: what a [`StructureError`] of the engine is as an
//! `op_refused`: the reason, the place in the op, the hint and the largest
//! position.

use super::super::sheet_op::SheetOp;
use super::super::stop::{Extra, Stop};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::structure::{DefinedNameFault, SheetNameFault, StructureError};

/// An `op_refused` of the sheet ops, apart from the line and the op's name.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Refusal {
    pub(super) reason: OpRefusal,
    pub(super) pointer: &'static str,
    pub(super) hint: String,
    pub(super) max: Option<u64>,
}

impl Refusal {
    pub(super) fn new(reason: OpRefusal, pointer: &'static str, hint: &str) -> Self {
        Self {
            reason,
            pointer,
            hint: hint.to_owned(),
            max: None,
        }
    }

    /// The refusal of the op `op` on line `line`.
    pub(super) fn stop(self, line: u64, op: &str) -> Stop {
        let extra = Extra {
            max: self.max,
            ..Extra::default()
        };
        Stop::refused_with(line, op, self.pointer, self.reason, &self.hint, extra)
    }
}

/// The `op_refused` for the engine's error `error` on the op `op`; a `max` is
/// counted from 1, as the op writes positions.
pub(super) fn of(error: StructureError, op: &SheetOp) -> Refusal {
    refusal_of(error, Some(op))
}

/// As [`of`], with `None` as the op for one that is not a sheet op.
fn refusal_of(error: StructureError, op: Option<&SheetOp>) -> Refusal {
    use OpRefusal as R;
    match error {
        StructureError::SheetNameInvalid { reason, .. } => {
            Refusal::new(R::SheetNameInvalid, "/name", sheet_fault(reason))
        }
        StructureError::SheetNameTaken { other, .. } => {
            Refusal::new(R::SheetNameTaken, "/name", &other)
        }
        StructureError::DefinedNameInvalid { reason, .. } => {
            Refusal::new(R::DefinedNameInvalid, "/name", defined_fault(reason))
        }
        StructureError::DefinedNameTable { table, .. } => {
            Refusal::new(R::DefinedNameTable, "/name", &table)
        }
        StructureError::TableNameInvalid { reason, .. } => {
            Refusal::new(R::TableNameInvalid, "/name", defined_fault(reason))
        }
        StructureError::TableNameTaken { other, .. } => {
            Refusal::new(R::TableNameTaken, "/name", &other)
        }
        StructureError::SheetMissing { .. } => {
            let pointer = if matches!(
                op,
                Some(SheetOp::SetName { .. } | SheetOp::RemoveName { .. })
            ) {
                "/scope"
            } else {
                "/sheet"
            };
            Refusal::new(R::SheetMissing, pointer, "")
        }
        StructureError::PositionOutOfRange { sheets, .. } => {
            let sheets = u64::try_from(sheets).unwrap_or(u64::MAX);
            let adds = matches!(op, Some(SheetOp::Add { .. }));
            Refusal {
                max: Some(sheets.saturating_add(u64::from(adds))),
                ..Refusal::new(R::PositionOutOfRange, "/position", "")
            }
        }
        StructureError::LastSheet { .. } => Refusal::new(R::LastSheet, "/sheet", ""),
        StructureError::LastVisibleSheet { .. } => {
            let pointer = if matches!(op, Some(SheetOp::SetState { .. })) {
                "/state"
            } else {
                "/sheet"
            };
            Refusal::new(R::LastVisibleSheet, pointer, "")
        }
        StructureError::SheetHidden { .. } => Refusal::new(R::SheetHidden, "/sheet", ""),
        StructureError::SheetIdExhausted => Refusal::new(R::SheetIdExhausted, "/name", ""),
        StructureError::DefinedNameMissing { .. } => {
            Refusal::new(R::DefinedNameMissing, "/name", "")
        }
        StructureError::DefinedNamesTooMany => Refusal::new(R::DefinedNamesTooMany, "/name", ""),
        StructureError::FormulaLeadingEquals { .. } => {
            Refusal::new(R::FormulaLeadingEquals, "/formula", "")
        }
        StructureError::FormulaMalformed { .. } => {
            Refusal::new(R::FormulaMalformed, "/formula", "")
        }
        StructureError::FormulaSheetMissing { sheet, .. } => {
            Refusal::new(R::FormulaSheetMissing, "/formula", &sheet)
        }
    }
}

/// The `Stop` for the error `error` of setting the defined name of the auto
/// filter the op `op` of line `line` gives. The refusals are of what the
/// workbook had: the name of the sheet, which the op gives as `sheet`, and a
/// table or the number of the defined names, which no key of the op names, so
/// that their pointer is empty. Any other error is a failure of the engine: the
/// sheet was found before, and the engine makes the defined name and its
/// formula.
pub(super) fn of_filter(error: &StructureError, line: u64, op: &str) -> Stop {
    use OpRefusal as R;
    let refusal = match error {
        StructureError::SheetNameInvalid { reason, .. } => {
            Refusal::new(R::SheetNameInvalid, "/sheet", sheet_fault(*reason))
        }
        StructureError::DefinedNameTable { table, .. } => {
            Refusal::new(R::DefinedNameTable, "", table)
        }
        StructureError::DefinedNamesTooMany => Refusal::new(R::DefinedNamesTooMany, "", ""),
        other => return Stop::io(other.to_string()),
    };
    refusal.stop(line, op)
}

/// The `Stop` for the error `error` of taking the name of the table that the op
/// `op` of line `line` adds. Any error but a refusal of the name is a failure
/// of the engine: the sheet was found before.
pub(super) fn of_table(error: &StructureError, line: u64, op: &str) -> Stop {
    match error {
        StructureError::TableNameInvalid { .. } | StructureError::TableNameTaken { .. } => {
            refusal_of(error.clone(), None).stop(line, op)
        }
        other => Stop::io(other.to_string()),
    }
}

/// The rule of a sheet name, as the `hint` says it.
fn sheet_fault(fault: SheetNameFault) -> &'static str {
    match fault {
        SheetNameFault::Empty => "empty",
        SheetNameFault::TooLong => "too_long",
        SheetNameFault::Character => "character",
        SheetNameFault::Apostrophe => "apostrophe",
        SheetNameFault::Control => "control",
        SheetNameFault::Reserved => "reserved",
    }
}

/// The rule of a defined name, as the `hint` says it.
fn defined_fault(fault: DefinedNameFault) -> &'static str {
    match fault {
        DefinedNameFault::Character => "character",
        DefinedNameFault::Xml => "xml",
        DefinedNameFault::TooLong => "too_long",
        DefinedNameFault::Reference => "reference",
        DefinedNameFault::Boolean => "boolean",
        DefinedNameFault::ReservedPrefix => "reserved_prefix",
        DefinedNameFault::BuiltinScope => "builtin_scope",
    }
}

#[cfg(test)]
mod tests;
