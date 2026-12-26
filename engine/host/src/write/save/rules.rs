//! [`rule_refusal`]: the refusal of a formula of a data validation that the
//! sheet ops after its op make too long, which the engine finds when it writes
//! the worksheet.

use super::super::stop::{Extra, Stop};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::WriteError;

/// The `formula_too_long` refusal that `error` says, at the line of the op
/// that added the rule. `None` when `error` is another error.
pub(super) fn rule_refusal(error: &WriteError) -> Option<Stop> {
    let WriteError::RuleFormulaTooLong { line, limit } = error else {
        return None;
    };
    let extra = Extra {
        max: u64::try_from(*limit).ok(),
        ..Extra::default()
    };
    let reason = OpRefusal::FormulaTooLong;
    // Only a `dataValidation` op adds a rule that is written.
    let op = "dataValidation";
    Some(Stop::refused_with(*line, op, "", reason, "", extra))
}
