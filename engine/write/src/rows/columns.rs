//! [`ColumnSet`]: a set of the columns of a sheet, in 2 KiB whatever it holds,
//! and [`RowColumns`], the two sets a `RowsWriter` keeps of its rows.

use super::RowCell;
use std::fmt;
use xlsx_graft_cell::{CellValue, FormulaKind};

/// The columns of a word of the set.
const BITS: u16 = 64;
/// The words that hold the 16,384 columns of a sheet.
const WORDS: usize = 256;

/// A set of the columns of a sheet, 1 to 16,384.
#[derive(Clone, PartialEq, Eq)]
pub struct ColumnSet(Box<[u64; WORDS]>);

impl ColumnSet {
    fn new() -> Self {
        Self(Box::new([0; WORDS]))
    }

    /// The words that hold the columns `first` to `last`, each with the bits of
    /// those columns; none for a `first` after `last`. A column outside the
    /// sheet has no word.
    fn words(first: u16, last: u16) -> impl Iterator<Item = (usize, u64)> {
        let (low, high) = (first.saturating_sub(1), last.saturating_sub(1));
        (low / BITS..=high / BITS).map(move |word| {
            let from = if word == low / BITS { low % BITS } else { 0 };
            let to = if word == high / BITS {
                high % BITS
            } else {
                BITS - 1
            };
            let bits = (u64::MAX << from) & (u64::MAX >> (BITS - 1 - to));
            (usize::from(word), bits)
        })
    }

    /// Adds the columns `first` to `last`.
    fn add(&mut self, first: u16, last: u16) {
        for (word, bits) in Self::words(first, last) {
            self.0
                .get_mut(word)
                .into_iter()
                .for_each(|held| *held |= bits);
        }
    }

    /// Whether the set holds a column from `first` to `last`, both included.
    #[must_use]
    pub fn any_in(&self, first: u16, last: u16) -> bool {
        let mut words = Self::words(first, last);
        words.any(|(word, bits)| self.0.get(word).is_some_and(|held| held & bits != 0))
    }
}

impl fmt::Debug for ColumnSet {
    /// The columns of the set, in ascending order.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let columns = (1..=BITS * 256).filter(|&column| self.any_in(column, column));
        f.debug_set().entries(columns).finish()
    }
}

/// The columns the cells of the rows written are in.
#[derive(Debug, Clone)]
pub(super) struct RowColumns {
    /// The columns with a cell.
    pub(super) cells: ColumnSet,
    /// The columns the ranges of the array formulas cover.
    pub(super) arrays: ColumnSet,
}

impl RowColumns {
    pub(super) fn new() -> Self {
        Self {
            cells: ColumnSet::new(),
            arrays: ColumnSet::new(),
        }
    }

    /// Adds `cell`, which was written.
    pub(super) fn add(&mut self, cell: &RowCell<'_>) {
        self.cells.add(cell.column, cell.column);
        if let CellValue::Formula {
            kind: FormulaKind::Array { last } | FormulaKind::DynamicArray { last, .. },
            ..
        } = cell.value
        {
            self.arrays.add(cell.column, last.column());
        }
    }
}

#[cfg(test)]
mod tests;
