//! [`HeldMerges`]: the `merge` ops of an existing sheet that wait for the
//! save, each with the line of its op, and the refusal of the ranges the
//! engine does not merge.

use super::super::stop::{Extra, Stop};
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

    /// Removes every range held with the corners of `range`, and returns how
    /// many it removed.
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
        removed
    }

    /// How many ranges are held.
    pub(super) fn count(&self) -> usize {
        self.count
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

/// The `Stop` for the error `error` of merging the ranges `held`, each with
/// the line of its op.
fn refusal_of(held: &[(CellRange, u64)], error: MergeAllError) -> Stop {
    let MergeAllError { index, error } = error;
    let line = held.get(index).map_or(0, |(_, line)| *line);
    let (reason, hint, max) = match &error {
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
