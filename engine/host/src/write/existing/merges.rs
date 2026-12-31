//! [`HeldMerges`]: the `merge` ops of an existing sheet that wait for the
//! save, each with the line of its op, the ranges of the `merge` ops with
//! `clearValues`, which are merged when the op is applied, and the refusal of
//! the ranges the engine does not merge.
//!
//! A `merge` with `clearValues` merges its range in the `SheetEdit` and clears
//! the values of the range's cells other than its top-left one when its op is
//! applied, so that the value of a `cell` op after it is kept and the value of
//! a `cell` op before it is cleared; the range is refused at the line of its op
//! (`merge_overlap` for a range that overlaps a range the sheet holds when the
//! op is applied, `merge_table` for one that overlaps a table,
//! `merges_too_many`). The ranges of earlier `merge` ops without `clearValues`
//! are merged when the session saves, and a range of them that overlaps the
//! range of the `merge` with `clearValues` is refused when the session saves,
//! at the line of the earlier op.

use super::super::op_run::Run;
use super::super::stop::{Extra, Stop};
use super::super::totals::Totals;
use super::tables::added_header_refusal;
use super::{ExistingSheet, engine};
use std::collections::HashMap;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, MergeAllError, SheetEdit, SheetError};

/// The ranges to merge when the session saves.
#[derive(Default)]
pub(super) struct HeldMerges {
    /// The ranges, each with the line of the op that gave it, in the order
    /// given; one that an `unmerge` removed is `None`, so that the positions
    /// in `by_range` hold.
    merges: Vec<Option<(CellRange, u64)>>,
    /// The positions in `merges` of the ranges not removed, by their
    /// corners, so that `unmerge` does not look at every range.
    by_range: HashMap<CellRange, Vec<usize>>,
    /// How many ranges in `merges` are not removed.
    count: usize,
    /// The ranges of the `merge` ops with `clearValues`, each with the line of
    /// its op, which the `SheetEdit` merged when the op was applied and an
    /// `unmerge` may remove.
    merged: HashMap<CellRange, u64>,
}

impl HeldMerges {
    /// Holds the range `range` of the op on line `line`.
    pub(super) fn hold(&mut self, range: CellRange, line: u64) {
        self.by_range
            .entry(range)
            .or_default()
            .push(self.merges.len());
        self.merges.push(Some((range, line)));
        self.count += 1;
    }

    /// Keeps the range `range`, which the `merge` with `clearValues` on line
    /// `line` merged in the `SheetEdit`, so that the session counts it and an `unmerge` can
    /// remove it.
    pub(super) fn hold_merged(&mut self, range: CellRange, line: u64) {
        self.merged.insert(range, line);
    }

    /// Removes every range held with the corners of `range`, a range a
    /// `merge` with `clearValues` merged included, and returns how many it
    /// removed.
    pub(super) fn release(&mut self, range: CellRange) -> usize {
        let positions = self.by_range.remove(&range).unwrap_or_default();
        for position in &positions {
            self.merges
                .get_mut(*position)
                .into_iter()
                .for_each(|held| *held = None);
        }
        let removed = positions.len();
        self.count -= removed;
        removed + usize::from(self.merged.remove(&range).is_some())
    }

    /// How many ranges are held.
    pub(super) fn count(&self) -> usize {
        self.count + self.merged.len()
    }

    /// The ranges the ops merge, those with `clearValues` too, each with the
    /// line of its op.
    pub(super) fn given(&self) -> Vec<(CellRange, u64)> {
        let merged = self.merged.iter().map(|(range, line)| (*range, *line));
        self.merges
            .iter()
            .flatten()
            .copied()
            .chain(merged)
            .collect()
    }

    /// The edit `edit` with the ranges held merged.
    ///
    /// # Errors
    ///
    /// `merge_overlap` or `merge_table` at the line of the op of the range
    /// the engine refuses, and `merges_too_many` when the ranges and the sheet's
    /// own are more than a sheet holds. The ranges are checked against the
    /// ranges the sheet holds now, after every `unmerge`, and the overlap
    /// reported is the first found from the top row of the sheet down, so its
    /// op is not always the first that overlaps.
    pub(super) fn merge_into(self, mut edit: SheetEdit) -> Result<SheetEdit, Stop> {
        let held: Vec<(CellRange, u64)> = self.merges.iter().flatten().copied().collect();
        let ranges: Vec<CellRange> = held.iter().map(|(range, _)| *range).collect();
        match edit.merge_all(&ranges) {
            Ok(()) => Ok(edit),
            Err(error) => Err(refusal_of(&held, error)),
        }
    }
}

impl ExistingSheet<'_> {
    /// Holds the range `range` of the op on line `run.line` to merge when the
    /// session saves. `totals` counts the ranges the session holds in all.
    ///
    /// # Errors
    ///
    /// `merges_too_many` when the session holds the most ranges already.
    pub(super) fn merge(
        &mut self,
        run: &Run<'_>,
        range: CellRange,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.add_merge(run)?;
        self.merges.hold(range, run.line);
        Ok(())
    }

    /// Removes every range with the corners of `range`: the sheet's own and
    /// the ones held to merge.
    ///
    /// # Errors
    ///
    /// `merge_missing` when the sheet merges no such range.
    pub(super) fn unmerge(
        &mut self,
        run: &Run<'_>,
        range: CellRange,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let removed = self.merges.release(range);
        let in_part = self.edit.unmerge(range).is_ok();
        if removed == 0 && !in_part {
            let reason = OpRefusal::MergeMissing;
            return Err(Stop::refused(run.line, run.op, "/range", reason, ""));
        }
        totals.merges -= removed;
        Ok(())
    }

    /// Merges `range`, the range of the `merge` op with `clearValues` of
    /// `run`, and clears the values of its cells other than its top-left one.
    /// `totals` counts the ranges the session holds in all.
    ///
    /// # Errors
    ///
    /// `rows_replaced` after a `replaceRows` op and `row_in_appended_rows` for
    /// a range whose last row is not above the first row an `appendRows` op
    /// wrote (see `rows.rs`); `table_header` for one that clears a cell of the
    /// header of a table added (`tables.rs`); `merges_too_many` when the session holds
    /// 262,144 ranges already or the sheet would hold more than 262,144,
    /// `merge_overlap` for a range that overlaps a range the sheet holds when
    /// the op is applied and `merge_table` for one that overlaps a table, at
    /// this op's line.
    pub(super) fn clear_merge(
        &mut self,
        run: &mut Run<'_>,
        range: CellRange,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let last_row = range.last().row();
        self.rows
            .refusal(run, last_row, ("/clearValues", "/range"))?;
        added_header_refusal(self.tables.header_cleared(range), run, "/range")?;
        totals.add_merge(run)?;
        let merged = self.edit.merge(range);
        merged.map_err(|error| refusal_at(run.line, &error))?;
        engine(self.edit.clear_merged_values(range))?;
        self.merges.hold_merged(range, run.line);
        self.clears.push((range, run.line));
        self.edited = true;
        run.formulas = true;
        Ok(())
    }
}

/// The `Stop` for the error `error` of merging the ranges `held`, each with
/// the line of its op.
fn refusal_of(held: &[(CellRange, u64)], error: MergeAllError) -> Stop {
    let MergeAllError { index, error } = error;
    let line = held.get(index).map_or(0, |(_, line)| *line);
    refusal_at(line, &error)
}

/// The `Stop` for the error `error` of merging a range, for the op on line
/// `line`.
fn refusal_at(line: u64, error: &SheetError) -> Stop {
    let (reason, hint, max) = match error {
        SheetError::MergeOverlap { other, .. } => {
            (OpRefusal::MergeOverlap, other.to_string(), None)
        }
        SheetError::MergeTable { table, .. } => (OpRefusal::MergeTable, table.to_string(), None),
        SheetError::TooManyMerges { limit, .. } => {
            let max = u64::try_from(*limit).ok();
            (OpRefusal::MergesTooMany, String::new(), max)
        }
        other => return Stop::io(other.to_string()),
    };
    let extra = Extra {
        max,
        ..Extra::default()
    };
    Stop::refused_with(line, "merge", "/range", reason, &hint, extra)
}

#[cfg(test)]
mod tests;
