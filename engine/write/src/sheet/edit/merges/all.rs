//! `SheetEdit::merge_all`: many ranges merged in one call, with the checks of
//! `merge` made for the whole list at once.

use super::Merges;
use crate::sheet::edit::SheetEdit;
use crate::sheet::merges::overlap_indices;
use crate::sheet::{CellRange, MergedCells, SheetError};
use thiserror::Error;

/// The error of [`SheetEdit::merge_all`]: the range that is refused, by its
/// position in the list given (the list is not empty), and why. For
/// [`SheetError::MergeOverlap`] the range is the one of the first pair found
/// when the ranges are taken from the top row of the sheet down, not always
/// the first range in the list that `merge` would refuse.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("the range at position {index} of the list cannot be merged: {error}")]
pub struct MergeAllError {
    /// The position, from 0, in the list given, of the range that is refused:
    /// always a position in the list, which is not empty when an error is
    /// returned.
    pub index: usize,
    /// Why the range is refused.
    pub error: SheetError,
}

impl Merges {
    /// Merges `ranges`, as `SheetEdit::merge_all` says.
    pub(super) fn merge_all(&mut self, ranges: &[CellRange]) -> Result<(), MergeAllError> {
        if ranges.is_empty() {
            return Ok(());
        }
        let held: Vec<CellRange> = self.current().collect();
        let refused = count(held.len(), ranges.len())
            .or_else(|| single_cell(ranges))
            .or_else(|| self.table(ranges))
            .or_else(|| overlap(&held, ranges));
        if let Some(error) = refused {
            return Err(error);
        }
        ranges.iter().for_each(|&range| self.push(range));
        Ok(())
    }

    /// The first range of `ranges` that shares a cell with the `ref` of a
    /// table of the sheet.
    fn table(&self, ranges: &[CellRange]) -> Option<MergeAllError> {
        ranges.iter().enumerate().find_map(|(index, &range)| {
            let table = self.tables.iter().find(|table| table.overlaps(range))?;
            let error = SheetError::MergeTable {
                range,
                table: *table,
            };
            Some(MergeAllError { index, error })
        })
    }
}

/// The range of `ranges` that takes the sheet, which holds `held` ranges,
/// past the most it holds: the one `merge` refuses when the ranges are merged
/// one at a time.
fn count(held: usize, given: usize) -> Option<MergeAllError> {
    let limit = MergedCells::LIMIT;
    let past = held.saturating_add(given) > limit;
    // A part that has more ranges than the limit is refused at the first range
    // given (`ranges` is not empty here).
    let index = limit.saturating_sub(held);
    let count = held.saturating_add(index).saturating_add(1);
    let error = SheetError::TooManyMerges { count, limit };
    past.then_some(MergeAllError { index, error })
}

/// The first range of `ranges` that is one cell.
fn single_cell(ranges: &[CellRange]) -> Option<MergeAllError> {
    let index = ranges.iter().position(|range| range.is_single_cell())?;
    let range = *ranges.get(index)?;
    let error = SheetError::MergeSingleCell { range };
    Some(MergeAllError { index, error })
}

/// The range of `ranges` that shares a cell with a range held or with
/// another range of `ranges`: the first pair found when the ranges are taken
/// from the top row of the sheet down, which is not always the range `merge`
/// refuses first. Two ranges the part holds are not compared.
fn overlap(held: &[CellRange], ranges: &[CellRange]) -> Option<MergeAllError> {
    let (later, earlier) = overlap_indices(held, ranges)?;
    let index = later.checked_sub(held.len())?;
    let all = || held.iter().chain(ranges).copied();
    let (range, other) = (all().nth(later)?, all().nth(earlier)?);
    let error = SheetError::MergeOverlap { range, other };
    Some(MergeAllError { index, error })
}

impl SheetEdit {
    /// Merges the cells of each of `ranges`, in order (an empty `ranges`
    /// changes nothing and returns `Ok`, whatever the sheet holds): the same ranges as
    /// calling [`merge`](Self::merge) for each (an error aside, see below), in
    /// O((n + k) log 16,384) for the n ranges the sheet holds and the k
    /// given, where the calls take O(k (n + k)).
    ///
    /// When several ranges are refused, the error reported is of the first
    /// kind of this order: too many ranges, a range of one cell, a range that
    /// shares a cell with a table, then a range that shares a cell with
    /// another, and it is the first range of `ranges` of that kind, except
    /// for the overlap: the one reported is the first pair found when the
    /// ranges (the part's, then those given) are taken from the top row of
    /// the sheet down, which is not always the range `merge` refuses first
    /// when it is called for each (for `[G10:H11, H11:I12, G1:H2, H2:I3]`
    /// the range at position 3, `H2:I3`, is reported, with `G1:H2`), and
    /// `other` is one of the ranges it shares a cell with, not always the
    /// first. Two ranges of the part that share a cell are not looked at, as
    /// in `merge`. Nothing changes when an error is returned.
    ///
    /// # Errors
    ///
    /// [`MergeAllError`], whose `error` is a [`SheetError`] as `merge` returns
    /// it, and whose `index` is the position in `ranges` of the range that
    /// is refused. For [`SheetError::TooManyMerges`] it is the first range
    /// past the 262,144 the sheet holds.
    pub fn merge_all(&mut self, ranges: &[CellRange]) -> Result<(), MergeAllError> {
        self.merges.merge_all(ranges)
    }
}
