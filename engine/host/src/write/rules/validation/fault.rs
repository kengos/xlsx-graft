//! What an error of the engine about a data validation is as a [`Stop`]: of a
//! rule it cannot write ([`of_rule`]), of adding a rule to a sheet
//! ([`of_write`]) and of removing the rules of a range ([`of_sheet`]).

use crate::write::content_op::{Bound, Operands, ValidationKind};
use crate::write::fields::OpFault;
use crate::write::op_run::Run;
use crate::write::rows_fault::formula_reason;
use crate::write::stop::{Extra, Stop};
use xlsx_graft_diagnostics::{OpReason, OpRefusal};
use xlsx_graft_write::WriteError;
use xlsx_graft_write::formula::{FormulaError, MAX_FORMULA_UNITS, RuleFormulaError};
use xlsx_graft_write::sheet::{CellValueReason, DataValidationError, SheetError};

/// The `Stop` for `error`, which the rule of the kind `kind` of the op `run`
/// gave. An error that reading the op already rules out, such as a bound of a
/// type its kind does not take, is a failure of the engine.
pub(super) fn of_rule(run: &Run<'_>, kind: &ValidationKind, error: &DataValidationError) -> Stop {
    let bounds = bounds(kind);
    let invalid = |fault| Stop::in_op(run.line, run.op, fault);
    match error {
        DataValidationError::BoundValue { index, reason } => match (reason, bounds.get(*index)) {
            (CellValueReason::DateOutOfRange, Some((key, bound))) => {
                let tag = match bound {
                    Bound::DateTime(_) => "datetime",
                    _ => "date",
                };
                let reason = OpRefusal::DateOutOfRange;
                Stop::refused(run.line, run.op, &format!("{key}/{tag}"), reason, "")
            }
            (CellValueReason::InexactInteger, Some((key, _))) => {
                invalid(OpFault::at(OpReason::InexactInteger, key, ""))
            }
            _ => Stop::io(error.to_string()),
        },
        DataValidationError::MinAfterMax => invalid(OpFault::at(OpReason::MinAfterMax, "/max", "")),
        DataValidationError::Formula { index, error } => {
            // A list and a custom rule have no bound: their formula is the
            // `formula` of the op.
            let key = bounds.get(*index).map_or("", |(key, _)| key);
            let (reason, hint) = rule_formula(error);
            let too_long = matches!(
                error,
                RuleFormulaError::Formula(FormulaError::TooLong { .. })
            );
            let max = too_long.then_some(MAX_FORMULA_UNITS as u64);
            let fault = OpFault::at(reason, &format!("{key}/formula"), &hint);
            invalid(fault.with_max(max))
        }
        _ => Stop::io(error.to_string()),
    }
}

/// The bounds of a rule of the kind `kind`, `formula1` first, each with the
/// pointer to its key of the op.
fn bounds(kind: &ValidationKind) -> Vec<(&'static str, &Bound)> {
    match kind {
        ValidationKind::Whole(found)
        | ValidationKind::Decimal(found)
        | ValidationKind::Date(found)
        | ValidationKind::Time(found)
        | ValidationKind::TextLength(found) => match &found.operands {
            Operands::Two { min, max } => vec![("/min", min), ("/max", max)],
            Operands::One(value) => vec![("/value", value)],
        },
        ValidationKind::List { .. } | ValidationKind::Custom(_) => Vec::new(),
    }
}

/// What a formula that uses cells of a named sheet, and cannot be written as
/// it is, has to be given instead.
const DEFINED_NAME: &str = "a defined name";

/// The reason and the hint of a formula of a rule that the engine refuses.
fn rule_formula(error: &RuleFormulaError) -> (OpReason, String) {
    let reason = match error {
        RuleFormulaError::Formula(error) => return formula_reason(error),
        RuleFormulaError::OtherWorkbook => OpReason::FormulaOtherWorkbook,
        RuleFormulaError::ThreeDReference => OpReason::FormulaThreeDReference,
        RuleFormulaError::StructuredReference => OpReason::FormulaStructuredReference,
        RuleFormulaError::ArrayConstant => OpReason::FormulaArrayConstant,
        RuleFormulaError::UnionOperator => OpReason::FormulaUnionOperator,
        RuleFormulaError::IntersectionOperator => OpReason::FormulaIntersectionOperator,
        RuleFormulaError::LambdaParameter => OpReason::FormulaLambdaParameter,
        RuleFormulaError::RangeOperator => OpReason::FormulaRangeOperator,
        RuleFormulaError::ListNotReference => {
            return (OpReason::FormulaListNotReference, DEFINED_NAME.to_owned());
        }
        RuleFormulaError::OtherSheetRange => {
            return (OpReason::FormulaOtherSheetRange, DEFINED_NAME.to_owned());
        }
        // `Empty`, `StrayBang`, and any reason without one of its own here.
        _ => OpReason::FormulaMalformed,
    };
    (reason, String::new())
}

/// The `Stop` for `error`, which adding the data validation of the op `run` to
/// a sheet gave.
pub(in crate::write) fn of_write(run: &Run<'_>, error: WriteError) -> Stop {
    match error {
        WriteError::TooManyDataValidations { limit } => {
            let reason = OpRefusal::DataValidationsTooMany;
            too_many(run, reason, limit)
        }
        WriteError::Sheet(error) => of_sheet(run, error),
        error => error.into(),
    }
}

/// The `Stop` for `error`, which the rules of a sheet gave for the op `run`.
pub(in crate::write) fn of_sheet(run: &Run<'_>, error: SheetError) -> Stop {
    let refused = |reason, hint: &str| Stop::refused(run.line, run.op, "/range", reason, hint);
    match error {
        SheetError::RuleRangesTooMany { limit } => {
            too_many(run, OpRefusal::RuleRangesTooMany, limit)
        }
        SheetError::DataValidationOverlap { other, .. } => {
            refused(OpRefusal::DataValidationOverlap, &other.to_string())
        }
        SheetError::DataValidationMissing { .. } => refused(OpRefusal::DataValidationMissing, ""),
        SheetError::RulePartlyInRange { rule, .. } => {
            refused(OpRefusal::RulePartlyInRange, &rule.to_string())
        }
        error => Stop::io(error.to_string()),
    }
}

/// The refusal `reason` of the op `run`, which would take the rules of a sheet
/// past `max`.
fn too_many(run: &Run<'_>, reason: OpRefusal, max: usize) -> Stop {
    let extra = Extra {
        max: u64::try_from(max).ok(),
        ..Extra::default()
    };
    Stop::refused_with(run.line, run.op, "", reason, "", extra)
}

#[cfg(test)]
mod tests;
