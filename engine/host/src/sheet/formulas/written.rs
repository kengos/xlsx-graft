//! What one `f` says on its own, with no other cell's formula: whether it is
//! empty, the range of an array formula, and its text as a view states it.

use crate::formula::{FormulaOmitted, StatedFormula};
use xlsx_graft_read::{CellFormula, CellRange, FormulaText};

/// Whether the `f` holds no text at all, which is not the same as text that
/// was not kept.
pub(super) fn is_empty(formula: &CellFormula) -> bool {
    matches!(&formula.text, Some(FormulaText::Whole(text)) if text.is_empty())
}

/// The range of the array formula `formula`, when it starts at the formula's
/// cell.
pub(super) fn array_range(formula: &CellFormula) -> Option<CellRange> {
    formula.range.filter(|range| range.first() == formula.cell)
}

/// A formula left out for `reason`.
pub(super) fn left_out(reason: FormulaOmitted) -> StatedFormula {
    StatedFormula::Omitted(reason)
}

/// The text written in the cell, as a view states it.
pub(super) fn as_written(formula: &CellFormula) -> StatedFormula {
    match &formula.text {
        Some(text) => StatedFormula::of(text.clone()),
        None => left_out(FormulaOmitted::Unreadable),
    }
}
