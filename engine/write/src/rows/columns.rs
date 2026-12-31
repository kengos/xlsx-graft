//! [`ColumnSet`]: a set of columns of a sheet, and [`WrittenColumns`], the ones
//! a `RowsWriter` wrote to: with the first and last row they say whether the rows
//! have something in a table, and take the same memory for any number of rows.

use super::RowCell;
use std::ops::RangeInclusive;
use xlsx_graft_cell::{CellValue, FormulaKind};

/// The columns of a sheet, in words of 64.
const WORDS: usize = 16_384 / 64;

/// A set of the columns of a sheet, from 1 (A) to 16,384 (XFD): 2 KiB, whatever
/// it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnSet {
    words: Box<[u64; WORDS]>,
}

impl Default for ColumnSet {
    /// The set with no column.
    fn default() -> Self {
        Self {
            words: Box::new([0; WORDS]),
        }
    }
}

impl ColumnSet {
    /// Adds the columns `first` to `last`.
    pub fn insert(&mut self, first: u16, last: u16) {
        let words = self.words.get_mut(span(first, last)).into_iter().flatten();
        let words = words.zip(word_of(first)..);
        words.for_each(|(word, index)| *word |= mask(index, first, last));
    }

    /// Whether one of the columns `first` to `last` is in the set.
    #[must_use]
    pub fn meets(&self, first: u16, last: u16) -> bool {
        let words = self.words.get(span(first, last)).into_iter().flatten();
        let mut words = words.zip(word_of(first)..);
        words.any(|(word, index)| word & mask(index, first, last) != 0)
    }
}

/// The index of the word that holds the column `column`.
fn word_of(column: u16) -> usize {
    usize::from(column.saturating_sub(1)) / 64
}

/// The indices of the words that hold the columns `first` to `last`.
fn span(first: u16, last: u16) -> RangeInclusive<usize> {
    word_of(first)..=word_of(last)
}

/// The bits of the columns `first` to `last` in the word `index`, one of their
/// [`span`]. The lowest bit of a word is its first column.
fn mask(index: usize, first: u16, last: u16) -> u64 {
    let bit = |column: u16| column.saturating_sub(1) % 64;
    let from = if index == word_of(first) {
        bit(first)
    } else {
        0
    };
    let to = if index == word_of(last) {
        bit(last)
    } else {
        63
    };
    (u64::MAX << from) & (u64::MAX >> (63 - to))
}

/// The columns the rows written have something in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct WrittenColumns {
    /// Those with a cell.
    pub(super) cells: ColumnSet,
    /// Those the range of an array formula covers.
    pub(super) arrays: ColumnSet,
}

impl WrittenColumns {
    /// Adds the columns of `cell`, which was written.
    pub(super) fn add(&mut self, cell: &RowCell<'_>) {
        self.cells.insert(cell.column, cell.column);
        if let CellValue::Formula { kind, .. } = cell.value
            && let FormulaKind::Array { last } | FormulaKind::DynamicArray { last, .. } = kind
        {
            self.arrays.insert(cell.column, last.column());
        }
    }
}
