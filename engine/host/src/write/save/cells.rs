//! [`cell_refusal`]: the refusal of a cell that a formula of the worksheet owns
//! and that a `cell` or `addTable` op wrote a value to or a `merge` op with `clearValues`
//! cleared, which the engine finds when it writes the worksheet.

use super::super::book::{CellLines, Written};
use super::super::stop::Stop;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::WriteError;
use xlsx_graft_write::sheet::CellRange;

/// The `cell_in_formula` refusal that `error` says, with the formula's range
/// as the hint: at the line of the last `cell` or `addTable` op that wrote a
/// value to the cell (`lines`), at the `/at` of the op, or at the line of the last `merge`
/// op with `clearValues` that cleared the cell, at its `/range`, whichever op
/// has the later line. A `merge` with `clearValues` clears the cells of its
/// range other than the top-left one. `None` when `error` is another error,
/// or when no op wrote a value to or cleared that cell of that worksheet: the
/// failure is then the engine's, and is reported as such.
pub(super) fn cell_refusal(error: &WriteError, lines: &CellLines) -> Option<Stop> {
    let WriteError::CellInFormula {
        part, cell, range, ..
    } = error
    else {
        return None;
    };
    let (line, op, pointer) = latest(lines.get(part)?, *cell)?;
    let reason = OpRefusal::CellInFormula;
    Some(Stop::refused(line, op, pointer, reason, &range.to_string()))
}

/// The line, the name and the pointer of the later of the last op that
/// wrote a value to `cell` and the last `merge` op that cleared it, in
/// `written`; `None` when no op did either.
fn latest(written: &Written, cell: CellRef) -> Option<(u64, &'static str, &'static str)> {
    let own = written.cells.get(&cell).copied();
    let cleared = written.clears.iter();
    let cleared = cleared.filter(|(cleared, _)| clears(*cleared, cell));
    let cleared = cleared.map(|(_, line)| *line).max();
    match (own, cleared) {
        (Some(own), Some(cleared)) if cleared > own.0 => Some((cleared, "merge", "/range")),
        (Some((own, op)), _) => Some((own, op, "/at")),
        (None, Some(cleared)) => Some((cleared, "merge", "/range")),
        (None, None) => None,
    }
}

/// Whether a `merge` with `clearValues` of the range `range` clears the cell
/// `cell`: the range holds the cell and the cell is not its top-left cell.
fn clears(range: CellRange, cell: CellRef) -> bool {
    let (first, last) = (range.first(), range.last());
    let rows = first.row()..=last.row();
    let columns = first.column()..=last.column();
    first != cell && rows.contains(&cell.row()) && columns.contains(&cell.column())
}

#[cfg(test)]
mod tests;
