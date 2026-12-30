//! [`ArrayRanges`]: the ranges of the array formulas read so far, and which
//! of them a cell lies in.
//!
//! A range starts at the cell of its formula and the rows are read from the
//! top, so every range remembered starts at or above the row asked about. Of
//! the ranges that cover a column, only the one that reaches furthest down is
//! therefore held: when it does not reach the row, none does. A range is held
//! once for each block of 128 columns it covers whole, and once for each
//! column of the blocks it covers in part, so what is held does not grow with
//! the number of ranges.

use std::cmp::Reverse;
use xlsx_graft_read::{CellRange, CellRef};

/// The most ranges remembered, which bounds the time spent on them: what is
/// held does not grow with their number.
const MAX_ARRAYS: usize = 65_536;
/// The columns of one block.
const BLOCK: usize = 128;
/// The columns of a sheet.
const COLUMNS: usize = CellRef::MAX_COLUMN as usize;

/// The range that reaches furthest down of those covering a column or a
/// block: its last row and its first cell. Of two ending in one row, the
/// greater is the one whose first cell was read first.
type Cover = Option<(u32, Reverse<CellRef>)>;

/// The ranges of the array formulas read so far.
#[derive(Debug, Default)]
pub(super) struct ArrayRanges {
    /// By column from A; empty until a range is remembered.
    columns: Vec<Cover>,
    /// By block of [`BLOCK`] columns; empty until a range is remembered.
    blocks: Vec<Cover>,
    /// The ranges remembered.
    count: usize,
    /// Whether a range was not remembered.
    over: bool,
}

impl ArrayRanges {
    /// Takes `range`, which starts at the cell of its array formula. A range
    /// of that cell alone gives no other cell a value, so it is not held nor
    /// counted.
    pub(super) fn remember(&mut self, range: CellRange) {
        let (first, last) = (range.first(), range.last());
        if last <= first {
            return;
        }
        if self.count >= MAX_ARRAYS {
            self.over = true;
            return;
        }
        self.count = self.count.saturating_add(1);
        self.columns.resize(COLUMNS, None);
        self.blocks.resize(COLUMNS.div_ceil(BLOCK), None);
        let cover = Some((last.row(), Reverse(first)));
        let (start, end) = (index(first), usize::from(last.column()));
        // The blocks covered whole, then the columns before and after them.
        let (first_block, end_block) = (start.div_ceil(BLOCK), end / BLOCK);
        let before = first_block.saturating_mul(BLOCK).min(end);
        let after = end_block.saturating_mul(BLOCK).max(before);
        widen(&mut self.columns, start, before, cover);
        widen(&mut self.blocks, first_block, end_block, cover);
        widen(&mut self.columns, after, end, cover);
    }

    /// The cell of the array formula that gave `cell` its value: of the
    /// ranges `cell` lies in, the one that reaches furthest down, and of
    /// those ending in one row the one read first.
    pub(super) fn around(&self, cell: CellRef) -> Option<CellRef> {
        let column = index(cell);
        let held = |covers: &[Cover], at: usize| covers.get(at).copied().flatten();
        let (last_row, Reverse(from)) =
            held(&self.columns, column).max(held(&self.blocks, column / BLOCK))?;
        (last_row >= cell.row()).then_some(from)
    }

    /// Whether a range was not remembered.
    pub(super) fn over(&self) -> bool {
        self.over
    }
}

/// The column of `cell`, counted from 0.
fn index(cell: CellRef) -> usize {
    usize::from(cell.column()).saturating_sub(1)
}

/// Puts `cover` in the places from `start` up to `end` of `covers` that hold
/// a smaller one.
fn widen(covers: &mut [Cover], start: usize, end: usize, cover: Cover) {
    for held in covers.iter_mut().take(end).skip(start) {
        *held = (*held).max(cover);
    }
}
