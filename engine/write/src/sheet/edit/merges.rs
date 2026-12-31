//! The merged ranges of a `SheetEdit`: the `mergeCell`s the part has, those
//! `unmerge` removed and those `merge` added, checked as each call is made.
//! `merges/stream.rs` writes them.

mod all;
mod stream;

pub use all::MergeAllError;

use super::SheetEdit;
use crate::sheet::{CellRange, MergedCells, SheetError};
use std::collections::HashMap;
use std::io::{self, Write};

/// A `mergeCell` of the part.
#[derive(Debug)]
pub(super) struct Entry {
    /// Its `ref`; `None` when it cannot be read as a range, so it is not
    /// compared in the overlap check and not counted toward the 262,144
    /// ranges that `merge` checks (it is counted in the `count` written).
    pub(super) range: Option<CellRange>,
    /// Whether `unmerge` removed it.
    removed: bool,
}

impl Entry {
    pub(super) fn new(range: Option<CellRange>) -> Self {
        Self {
            range,
            removed: false,
        }
    }
}

/// Where a range the sheet holds is kept.
#[derive(Debug, Clone, Copy)]
enum Slot {
    /// The position in `Merges::entries`.
    Part(usize),
    /// The position in `Merges::added`.
    Added(usize),
}

/// The merged ranges of the sheet and what the calls did to them.
#[derive(Debug)]
pub(super) struct Merges {
    /// The `mergeCell`s of the part, in order. A part with more than one
    /// `mergeCells` cannot be written when a range is merged or unmerged
    /// (`SheetEdit::apply` refuses it), so the position of a `mergeCell` is
    /// its number among all the `mergeCell`s of the part.
    entries: Vec<Entry>,
    /// The ranges `merge` added, in order; one that `unmerge` removed stays,
    /// marked `removed`, so that the positions in `index` hold.
    added: Vec<Entry>,
    /// The ranges the sheet holds now, by their corners, with the places
    /// that keep them, so that `unmerge` does not look at every range.
    index: HashMap<CellRange, Vec<Slot>>,
    /// The `ref` of each table of the sheet.
    tables: Vec<CellRange>,
    /// Whether a call changed the ranges.
    changed: bool,
}

impl Merges {
    pub(super) fn new(entries: Vec<Entry>, tables: Vec<CellRange>) -> Self {
        let mut index: HashMap<CellRange, Vec<Slot>> = HashMap::new();
        for (position, entry) in entries.iter().enumerate() {
            if let Some(range) = entry.range {
                index.entry(range).or_default().push(Slot::Part(position));
            }
        }
        Self {
            entries,
            added: Vec::new(),
            index,
            tables,
            changed: false,
        }
    }

    pub(super) fn changed(&self) -> bool {
        self.changed
    }

    /// Gives the table at `position`, among the tables of the sheet, the range
    /// `range`.
    pub(super) fn set_table(&mut self, position: usize, range: CellRange) {
        let table = self.tables.get_mut(position);
        table.into_iter().for_each(|table| *table = range);
    }

    /// The `ref` of each table of the sheet.
    pub(super) fn tables(&self) -> &[CellRange] {
        &self.tables
    }

    /// The ranges the sheet holds now: the part's that were not removed,
    /// then those added.
    fn current(&self) -> impl Iterator<Item = CellRange> + '_ {
        let kept = self.entries.iter().filter(|entry| !entry.removed);
        let added = self.added.iter().filter(|entry| !entry.removed);
        kept.chain(added).filter_map(|entry| entry.range)
    }

    /// Merges `range`, as `SheetEdit::merge` says.
    pub(super) fn merge(&mut self, range: CellRange) -> Result<(), SheetError> {
        if range.is_single_cell() {
            return Err(SheetError::MergeSingleCell { range });
        }
        let count = self.current().count().saturating_add(1);
        if count > MergedCells::LIMIT {
            return Err(SheetError::TooManyMerges {
                count,
                limit: MergedCells::LIMIT,
            });
        }
        if let Some(other) = self.current().find(|other| other.overlaps(range)) {
            return Err(SheetError::MergeOverlap { range, other });
        }
        if let Some(&table) = self.tables.iter().find(|table| table.overlaps(range)) {
            return Err(SheetError::MergeTable { range, table });
        }
        self.push(range);
        Ok(())
    }

    /// Adds `range`, which the checks of `merge` allowed, to the ranges the
    /// sheet holds.
    fn push(&mut self, range: CellRange) {
        let slot = Slot::Added(self.added.len());
        self.index.entry(range).or_default().push(slot);
        self.added.push(Entry::new(Some(range)));
        self.changed = true;
    }

    /// Whether the sheet holds a range with the corners of `range` now.
    pub(super) fn holds(&self, range: CellRange) -> bool {
        self.index.contains_key(&range)
    }

    /// Removes every range equal to `range`, as `SheetEdit::unmerge` says.
    pub(super) fn unmerge(&mut self, range: CellRange) -> Result<(), SheetError> {
        let Some(slots) = self.index.remove(&range) else {
            return Err(SheetError::MergeMissing { range });
        };
        for slot in slots {
            let entry = match slot {
                Slot::Part(position) => self.entries.get_mut(position),
                Slot::Added(position) => self.added.get_mut(position),
            };
            entry.into_iter().for_each(|entry| entry.removed = true);
        }
        self.changed = true;
        Ok(())
    }

    /// Writes a new `mergeCells` of the ranges added, for a part that has
    /// none.
    pub(super) fn write_new(&self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        // `merge` kept `added` to what `MergedCells::new` checks (no range of one
        // cell, none that share a cell, no more than the sheet holds), so `new`
        // returns `Ok`; an `Err` would write nothing.
        let added = self.added.iter().filter(|entry| !entry.removed);
        let added = MergedCells::new(added.filter_map(|entry| entry.range).collect());
        added
            .into_iter()
            .try_for_each(|ranges| ranges.write(out, prefix))
    }
}

impl SheetEdit {
    /// The ranges the sheet merges now: those of the part that were not
    /// unmerged, then those the calls added, each in its order. A `mergeCell`
    /// whose `ref` is not a range is not in the list, nor is one that is in an
    /// `mc:AlternateContent`, around or inside a `mergeCells`, which
    /// [`veiled`](Self::veiled) says
    /// ([`add_table_part`](Self::add_table_part) refuses such a part).
    #[must_use]
    pub fn merged_ranges(&self) -> Vec<CellRange> {
        self.merges.current().collect()
    }

    /// Merges the cells of `range`.
    ///
    /// The check is O(n) in the ranges the sheet holds, so a caller that
    /// merges many ranges into a sheet that holds many pays O(k(n + k)):
    /// [`merge_all`](Self::merge_all) serves it in O((n + k) log 16,384).
    ///
    /// # Errors
    ///
    /// [`SheetError::MergeSingleCell`] for a range of one cell;
    /// [`SheetError::TooManyMerges`] when the sheet would hold more than
    /// 262,144 ranges (`count` is the number it would hold);
    /// [`SheetError::MergeOverlap`] when `range` shares a cell with a range
    /// the sheet holds now (`other`: the part's that were not unmerged, then
    /// the ranges that `merge` added to this `SheetEdit`; two ranges of the
    /// part that overlap each other are not looked at);
    /// [`SheetError::MergeTable`] when it shares a cell with the `ref` of a
    /// table of the sheet. Nothing changes.
    pub fn merge(&mut self, range: CellRange) -> Result<(), SheetError> {
        self.merges.merge(range)
    }

    /// Unmerges `range`: every range of the sheet with the same corners, the
    /// part's and the ranges that `merge` added to this `SheetEdit`, is
    /// removed. A `mergeCells` left with no range is not written.
    ///
    /// The cells of the range keep what they hold. A
    /// [`clear_merged_values`](Self::clear_merged_values) made for the range
    /// before is not undone: the values it clears are cleared in cells that
    /// are no longer merged. A caller that wants those values calls `unmerge`
    /// first, after which `clear_merged_values` refuses the range
    /// ([`SheetError::MergeMissing`]).
    ///
    /// # Errors
    ///
    /// [`SheetError::MergeMissing`] when the sheet holds no such range.
    /// Nothing changes.
    pub fn unmerge(&mut self, range: CellRange) -> Result<(), SheetError> {
        self.merges.unmerge(range)
    }
}
