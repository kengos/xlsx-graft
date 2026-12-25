//! [`Index`]: an index of the ranges of a [`RuleRanges`](super::RuleRanges),
//! to find the ranges that share a cell with a range without comparing all of
//! them.
//!
//! The positions of the ranges are sorted by the top row, then the left
//! column, and grouped 16 at a time; each group has the smallest range that
//! holds its ranges, and 16 of those are grouped again, up to a level of at
//! most 16. A search goes down only where the range of a group overlaps the
//! range looked for. When the ranges of the groups overlap and their members
//! do not, the search still compares every member.

use crate::sheet::CellRange;

/// How many members a group has.
const GROUP: usize = 16;

/// An index of some of the ranges of a list, those it was built from.
#[derive(Debug)]
pub(super) struct Index {
    /// The positions of the ranges, sorted by the range.
    order: Vec<u32>,
    /// `levels[0]` has the range of each group of `order`, `levels[n]` that of
    /// each group of `levels[n - 1]`.
    levels: Vec<Vec<CellRange>>,
}

/// The ranges that hold each group of `ranges`.
fn grouped(ranges: impl ExactSizeIterator<Item = CellRange>) -> Vec<CellRange> {
    let mut groups = Vec::with_capacity(ranges.len().div_ceil(GROUP));
    for (position, range) in ranges.enumerate() {
        match groups.last_mut().filter(|_| position % GROUP != 0) {
            Some(group) => *group = CellRange::union(*group, range),
            None => groups.push(range),
        }
    }
    groups
}

impl Index {
    /// The index of the ranges of `ranges` at the positions `order`.
    pub(super) fn new(ranges: &[CellRange], mut order: Vec<u32>) -> Self {
        order.sort_unstable_by_key(|&position| ranges.get(position as usize));
        let sorted = order.iter();
        let first = grouped(
            sorted
                .filter_map(|&position| ranges.get(position as usize).copied())
                .collect::<Vec<_>>()
                .into_iter(),
        );
        let mut levels = vec![first];
        while let Some(top) = levels.last().filter(|top| top.len() > GROUP) {
            let above = grouped(top.iter().copied());
            levels.push(above);
        }
        Self { order, levels }
    }

    /// How many ranges the index was built from.
    pub(super) fn len(&self) -> usize {
        self.order.len()
    }

    /// Calls `found` with the position of each range indexed that shares a
    /// cell with `range`, in no particular order. `ranges` is the list the
    /// index was built from, with any ranges added to it since.
    pub(super) fn search(
        &self,
        ranges: &[CellRange],
        range: CellRange,
        found: &mut impl FnMut(usize),
    ) {
        let top = self.levels.len().saturating_sub(1);
        let count = self.levels.get(top).map_or(0, Vec::len);
        // The groups left to look at, as their level and position.
        let mut left: Vec<(usize, usize)> = (0..count).map(|group| (top, group)).collect();
        while let Some((level, group)) = left.pop() {
            let held = self.levels.get(level).and_then(|level| level.get(group));
            if !held.is_some_and(|held| held.overlaps(range)) {
                continue;
            }
            let members = group * GROUP..(group + 1) * GROUP;
            match level.checked_sub(1) {
                Some(below) => {
                    let count = self.levels.get(below).map_or(0, Vec::len);
                    let members = members.start..members.end.min(count);
                    left.extend(members.map(|member| (below, member)));
                }
                None => {
                    let members = members.start..members.end.min(self.order.len());
                    let members = self.order.get(members).unwrap_or_default();
                    for &position in members {
                        let position = position as usize;
                        if ranges
                            .get(position)
                            .is_some_and(|held| held.overlaps(range))
                        {
                            found(position);
                        }
                    }
                }
            }
        }
    }
}
