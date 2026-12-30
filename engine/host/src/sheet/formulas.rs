//! [`CellFormulas`]: what a view says about the formula of each cell of a
//! sheet, its rows taken from the top: the formula written in the cell, the
//! formula of a shared formula shifted to the cell (`shared`), or the array
//! formula that gave the cell's value (`arrays`), with the formulas returned
//! held to a total (`returned`). It reads nothing but what it is given.

mod arrays;
mod returned;
mod shared;
mod written;

use crate::formula::{FormulaOmitted, StatedFormula};
use arrays::ArrayRanges;
use returned::ReturnedChars;
use shared::SharedFormulas;
use written::{array_range, as_written, is_empty, left_out};
use xlsx_graft_read::{CellFormula, CellRange, CellRef, FormulaKind};

/// What the view says about the formula of one cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FormulaFact {
    /// The cell has a formula.
    Own {
        /// The formula, or why it is left out.
        formula: StatedFormula,
        /// The range of the array formula whose first cell this is.
        array: Option<CellRange>,
        /// The first cell of the shared formula, when `formula` is left out
        /// as [`FormulaOmitted::Shared`] and that cell is known.
        shared_from: Option<CellRef>,
    },
    /// The cell's value is a result of the array formula in `from`.
    ArrayResult {
        /// The first cell of the array formula.
        from: CellRef,
    },
}

/// What the rows taken so far leave for the later cells: the first cells of
/// shared formulas, the ranges of array formulas and the total of the
/// formulas returned.
#[derive(Debug, Default)]
pub(super) struct CellFormulas {
    shared: SharedFormulas,
    arrays: ArrayRanges,
    returned: ReturnedChars,
}

impl CellFormulas {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// The facts of the cells of one row, in cell order: `formulas` are the
    /// row's formulas, `valued` its cells with a value from the left, and
    /// `asked` says whether a cell's fact is wanted. The rows are given from
    /// the top, and the first cells and array ranges of the cells not asked
    /// for are remembered too. A cell is not listed when its `f` is empty and
    /// neither shared nor a data table, or when it has no `f` and lies in no
    /// array range remembered.
    pub(super) fn row(
        &mut self,
        formulas: &[CellFormula],
        valued: impl IntoIterator<Item = CellRef>,
        asked: impl Fn(CellRef) -> bool,
    ) -> Vec<(CellRef, FormulaFact)> {
        let mut valued = (valued.into_iter()).filter(|cell| asked(*cell)).peekable();
        let mut facts = Vec::new();
        for formula in formulas {
            while let Some(cell) = valued.next_if(|cell| *cell < formula.cell) {
                facts.extend(self.result(cell));
            }
            // A cell with an `f` of its own, even an empty one, is not
            // given as a result of an array formula.
            valued.next_if_eq(&formula.cell);
            self.remember(formula);
            if asked(formula.cell) {
                facts.extend(self.own(formula).map(|fact| (formula.cell, fact)));
            }
        }
        for cell in valued {
            facts.extend(self.result(cell));
        }
        facts
    }

    /// Whether a fact was left out because of a limit: a formula was left out
    /// as [`FormulaOmitted::Limit`], or an array range was not remembered.
    pub(super) fn truncated(&self) -> bool {
        self.returned.limited() || self.arrays.over()
    }

    /// The fact of a cell with a value and no `f`.
    fn result(&self, cell: CellRef) -> Option<(CellRef, FormulaFact)> {
        let from = self.arrays.around(cell)?;
        Some((cell, FormulaFact::ArrayResult { from }))
    }

    /// Keeps what later cells need of `formula`, the first cell of a shared
    /// formula or the range of an array formula, and forgets the earlier first
    /// cells of shared formulas that it may replace: a shared or unknown `f`
    /// with text forgets the one of its `si`, and all of them when no `si` can
    /// be read.
    fn remember(&mut self, formula: &CellFormula) {
        if is_empty(formula) {
            return;
        }
        self.shared.written(formula);
        if formula.kind == FormulaKind::Array
            && let Some(range) = array_range(formula)
        {
            self.arrays.remember(range);
        }
    }

    /// The fact of the cell `formula` is written in; `None` when its `f` is
    /// empty and its kind is neither shared nor data table.
    fn own(&mut self, formula: &CellFormula) -> Option<FormulaFact> {
        let (stated, array, shared_from) = match formula.kind {
            FormulaKind::DataTable => (left_out(FormulaOmitted::DataTable), None, None),
            FormulaKind::Shared if is_empty(formula) => {
                let (stated, from) = self.shared.expanded(formula.cell, formula.shared_index);
                (stated, None, from)
            }
            _ if is_empty(formula) => return None,
            FormulaKind::Unknown => (left_out(FormulaOmitted::Unreadable), None, None),
            FormulaKind::Array => match array_range(formula) {
                Some(range) => (as_written(formula), Some(range), None),
                None => (left_out(FormulaOmitted::Unreadable), None, None),
            },
            FormulaKind::Normal | FormulaKind::Shared => (as_written(formula), None, None),
        };
        Some(FormulaFact::Own {
            formula: self.returned.counted(stated),
            array,
            shared_from,
        })
    }
}

#[cfg(test)]
mod tests;
