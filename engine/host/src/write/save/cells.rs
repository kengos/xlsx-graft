//! [`cell_refusal`]: the refusal of a value a `cell` op wrote to a cell that a
//! formula of the worksheet owns, which the engine finds when it writes the
//! worksheet.

use super::super::book::CellLines;
use super::super::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::WriteError;

/// The `cell_in_formula` refusal that `error` says, at the line of the last
/// `cell` op that wrote a value to the cell (`lines`), at the `/at` of the op,
/// with the formula's range as the hint. `None` when `error` is another error,
/// or when no op wrote a value to that cell of that worksheet: the failure is
/// then the engine's, and is reported as such.
pub(super) fn cell_refusal(error: &WriteError, lines: &CellLines) -> Option<Stop> {
    let WriteError::CellInFormula {
        part, cell, range, ..
    } = error
    else {
        return None;
    };
    let line = lines.get(part)?.get(cell)?;
    let reason = OpRefusal::CellInFormula;
    Some(Stop::refused(
        *line,
        "cell",
        "/at",
        reason,
        &range.to_string(),
    ))
}

#[cfg(test)]
mod tests;
