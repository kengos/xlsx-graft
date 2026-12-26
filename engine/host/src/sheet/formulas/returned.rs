//! [`ReturnedChars`]: the total of the formulas a view returns, over all
//! cells, and the limit on it.

use super::written::left_out;
use crate::formula::{FormulaOmitted, StatedFormula};

/// The most characters of formulas returned, over all cells.
pub(super) const MAX_FORMULA_CHARS: usize = 1_000_000;

/// The formulas returned so far, counted.
#[derive(Debug, Default)]
pub(super) struct ReturnedChars {
    /// The characters of the formulas returned, and of those left out as
    /// past [`MAX_FORMULA_CHARS`].
    chars: usize,
    /// Whether a formula was left out as [`FormulaOmitted::Limit`].
    limited: bool,
}

impl ReturnedChars {
    /// `formula` held to [`MAX_FORMULA_CHARS`] with the formulas counted
    /// before it. A formula past the limit still counts, so no later formula
    /// is returned.
    pub(super) fn counted(&mut self, formula: StatedFormula) -> StatedFormula {
        self.chars = self.chars.saturating_add(formula.chars());
        let formula = match formula {
            StatedFormula::Stated(_) if self.chars > MAX_FORMULA_CHARS => {
                left_out(FormulaOmitted::Limit)
            }
            other => other,
        };
        self.limited |= formula == left_out(FormulaOmitted::Limit);
        formula
    }

    /// Whether a formula was left out as [`FormulaOmitted::Limit`], by
    /// [`counted`](Self::counted) or before it was given to it.
    pub(super) fn limited(&self) -> bool {
        self.limited
    }
}
