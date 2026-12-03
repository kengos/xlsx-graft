//! [`ColumnRuns`]: the columns of a sheet that have a value, held as runs of
//! columns, each from its first column to its last, that share the value.

use std::collections::BTreeMap;

/// The columns that have a value `W` (a width), as runs: the first column of
/// each run to its last column and its value. The runs do not overlap, and a
/// later value replaces an earlier one, so a run it overlaps is shortened or
/// removed.
#[derive(Default)]
pub(super) struct ColumnRuns<W: Copy> {
    runs: BTreeMap<u16, (u16, W)>,
}

impl<W: Copy> ColumnRuns<W> {
    /// How many runs there are.
    pub(super) fn len(&self) -> usize {
        self.runs.len()
    }

    /// The runs as `(first, last, value)`, by their first column.
    pub(super) fn iter(&self) -> impl Iterator<Item = (u16, u16, W)> + '_ {
        self.runs
            .iter()
            .map(|(&first, &(last, value))| (first, last, value))
    }

    /// Gives the columns `first` to `last` the value `value`; the caller
    /// guarantees `first <= last` (`BTreeMap::range` panics for `first > last`).
    /// The runs that overlap them are removed, and the part of one that lies
    /// outside is kept, so the time it takes grows with the number of runs it
    /// replaces.
    pub(super) fn set(&mut self, first: u16, last: u16, value: W) {
        // The run that starts before `first` may end at or after `first`, and
        // so overlap the columns.
        let before = self.runs.range(..first).next_back();
        let overlapping_before = before
            .filter(|(_, (end, _))| *end >= first)
            .map(|(&key, &run)| (key, run));
        let inside: Vec<(u16, (u16, W))> = (self.runs.range(first..=last))
            .map(|(&key, &run)| (key, run))
            .collect();
        // At most one of these runs ends past `last`, and the part past it is
        // a run of its own.
        let tail = (overlapping_before.iter().chain(&inside)).find(|(_, (end, _))| *end > last);
        let tail = tail.map(|&(_, (end, old))| (end, old));
        if let Some((key, (_, old))) = overlapping_before {
            self.runs.insert(key, (first - 1, old));
        }
        for (key, _) in &inside {
            self.runs.remove(key);
        }
        if let Some((end, old)) = tail {
            self.runs.insert(last + 1, (end, old));
        }
        self.runs.insert(first, (last, value));
    }
}

#[cfg(test)]
mod tests;
