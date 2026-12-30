//! [`RuleRanges`]: the cell ranges of the rules of one list, each rule with
//! whether it was removed, and the questions asked of them: whether new ranges
//! share a cell with one held, and which rules a range holds.

mod index;

use super::{CellRange, Sqref};
use index::Index;

/// Up to this many ranges added, or removed, since the index was made, their
/// number alone never makes it be made again. A call that looks for many
/// ranges may still make it again with fewer added ([`COMPARED_PER_HELD`]).
const SLACK: usize = 1024;

/// The index is made again when comparing one by one the ranges added since it
/// was made would compare more pairs than this many for each range held.
const COMPARED_PER_HELD: usize = 64;

/// A rule of a [`RuleRanges`] that has a range.
#[derive(Debug)]
struct Rule {
    /// How many rules were closed before it.
    number: usize,
    /// Where its ranges end in `RuleRanges::ranges`.
    end: usize,
    removed: bool,
}

/// The ranges of rules, rule after rule, in the order the rules were closed
/// (ended by [`end_rule`](Self::end_rule)). A rule is known by its number, the
/// count of the rules closed before it. A rule with no range is counted and has
/// no entry. At most [`RuleRanges::LIMIT`] ranges are held: a range past that
/// is left out and marks the whole value as over.
///
/// [`overlap`](Self::overlap) and [`inside`](Self::inside) search an index of
/// the ranges of the rules not removed (`rule_ranges/index.rs`), made at the
/// first call of either, and compare one by one the ranges added since it was
/// made. The index is made again when the ranges added since are more than
/// 1,024 and more than an eighth of the ranges held when it was made (those of
/// removed rules included), when the ranges removed since are more than 1,024
/// and more than an eighth of the ranges in the index, or when the ranges
/// added since times the ranges looked for by the call are more than 64 times
/// the ranges held. A group of the index whose range overlaps the range looked
/// for is searched even when none of its members does; at worst every range is
/// compared.
#[derive(Debug, Default)]
pub(in crate::sheet) struct RuleRanges {
    ranges: Vec<CellRange>,
    /// The rules with a range, by rising number.
    rules: Vec<Rule>,
    /// How many rules were closed.
    closed: usize,
    /// How many rules were removed.
    removed: usize,
    over: bool,
    index: Option<Index>,
    /// How many ranges of `ranges` there were when the index was made.
    covered: usize,
    /// How many ranges were removed since the index was made.
    removed_since: usize,
}

impl RuleRanges {
    /// The most ranges held.
    pub(in crate::sheet) const LIMIT: usize = 262_144;

    /// Adds a range to the rule that is being read.
    pub(in crate::sheet) fn add_range(&mut self, range: CellRange) {
        if self.ranges.len() >= Self::LIMIT {
            self.over = true;
            return;
        }
        self.ranges.push(range);
    }

    /// Ends the rule being read. A rule whose ranges could not all be read
    /// (`readable` false) holds no range.
    pub(in crate::sheet) fn end_rule(&mut self, readable: bool) {
        let start = self.rules.last().map_or(0, |rule| rule.end);
        if !readable {
            self.ranges.truncate(start);
        }
        if self.ranges.len() > start {
            self.rules.push(Rule {
                number: self.closed,
                end: self.ranges.len(),
                removed: false,
            });
        }
        self.closed += 1;
    }

    /// Adds a rule of the ranges of `sqref`; [`room`](Self::room) says first
    /// whether they fit.
    pub(in crate::sheet) fn push(&mut self, sqref: &Sqref) {
        sqref
            .ranges()
            .iter()
            .for_each(|&range| self.add_range(range));
        self.end_rule(true);
    }

    /// Whether `more` ranges fit, and none was left out before.
    pub(in crate::sheet) fn room(&self, more: usize) -> bool {
        !self.over && self.ranges.len().saturating_add(more) <= Self::LIMIT
    }

    /// Whether a range was left out because of [`Self::LIMIT`].
    pub(in crate::sheet) fn over(&self) -> bool {
        self.over
    }

    /// How many ranges are held, those of removed rules included.
    pub(in crate::sheet) fn range_count(&self) -> usize {
        self.ranges.len()
    }

    /// How many rules were not removed, rules with no range included.
    pub(in crate::sheet) fn len(&self) -> usize {
        self.closed - self.removed
    }

    /// The position in `rules` of the rule of `number`, if it has a range.
    fn entry(&self, number: usize) -> Option<usize> {
        self.rules
            .binary_search_by_key(&number, |rule| rule.number)
            .ok()
    }

    pub(in crate::sheet) fn is_removed(&self, number: usize) -> bool {
        let rule = self.entry(number).and_then(|at| self.rules.get(at));
        rule.is_some_and(|rule| rule.removed)
    }

    pub(in crate::sheet) fn any_removed(&self) -> bool {
        self.removed > 0
    }

    /// Where the ranges of the rule at `at` of `rules` start.
    fn start_of(&self, at: usize) -> usize {
        let before = at.checked_sub(1).and_then(|before| self.rules.get(before));
        before.map_or(0, |before| before.end)
    }

    /// The rules not removed that have a range, each with its number and its
    /// ranges.
    pub(in crate::sheet) fn live(&self) -> impl Iterator<Item = (usize, &[CellRange])> {
        (self.rules.iter().enumerate())
            .filter(|(_, rule)| !rule.removed)
            .map(|(at, rule)| (rule.number, self.ranges_of(at)))
    }

    /// The ranges of the rule at `at` of `rules`.
    fn ranges_of(&self, at: usize) -> &[CellRange] {
        let end = self.rules.get(at).map_or(0, |rule| rule.end);
        let ranges = self.ranges.get(self.start_of(at)..end);
        ranges.unwrap_or_default()
    }

    /// Makes the index when there is none, or when it no longer serves a call
    /// that looks for `looked_for` ranges, as the type says.
    fn refresh(&mut self, looked_for: usize) {
        let added = self.ranges.len().saturating_sub(self.covered);
        let held = self.ranges.len().saturating_mul(COMPARED_PER_HELD);
        let stale = self.index.as_ref().is_none_or(|index| {
            added > SLACK.max(self.covered / 8)
                || self.removed_since > SLACK.max(index.len() / 8)
                || added.saturating_mul(looked_for) > held
        });
        if !stale {
            return;
        }
        let live = (self.rules.iter().enumerate())
            .filter(|(_, rule)| !rule.removed)
            .flat_map(|(at, rule)| self.start_of(at)..rule.end);
        // No more ranges are held than a `u32` counts.
        let live = live.filter_map(|position| u32::try_from(position).ok());
        self.index = Some(Index::new(&self.ranges, live.collect()));
        self.covered = self.ranges.len();
        self.removed_since = 0;
    }

    /// Calls `found` with the position of each range held that shares a cell
    /// with `range`, those of rules removed since the index was made included,
    /// in no particular order.
    fn search(&self, range: CellRange, found: &mut impl FnMut(usize)) {
        let index = self.index.iter();
        index.for_each(|index| index.search(&self.ranges, range, found));
        for (position, held) in self.ranges.iter().enumerate().skip(self.covered) {
            if held.overlaps(range) {
                found(position);
            }
        }
    }

    /// The position in `rules` of the rule of the range at `position`.
    fn rule_of(&self, position: usize) -> usize {
        self.rules.partition_point(|rule| rule.end <= position)
    }

    /// Whether the rule at `at` of `rules` was not removed.
    fn kept(&self, at: usize) -> bool {
        self.rules.get(at).is_some_and(|rule| !rule.removed)
    }

    /// The first range held by a rule not removed, in the order of the rules,
    /// that shares a cell with one of `ranges`: that one of `ranges`, then the
    /// range held.
    pub(in crate::sheet) fn overlap(
        &mut self,
        ranges: &[CellRange],
    ) -> Option<(CellRange, CellRange)> {
        self.refresh(ranges.len());
        let mut first: Option<(usize, CellRange)> = None;
        for &new in ranges {
            self.search(new, &mut |position| {
                let earlier = first.is_none_or(|(first, _)| position < first);
                if earlier && self.kept(self.rule_of(position)) {
                    first = Some((position, new));
                }
            });
        }
        let (position, new) = first?;
        self.ranges.get(position).map(|&held| (new, held))
    }

    /// The numbers of the rules not removed whose ranges are all in `range`. A
    /// rule with no range is in no range.
    ///
    /// # Errors
    ///
    /// The smallest range that holds the ranges of the first rule not removed
    /// that shares a cell with `range` and is not all in it.
    pub(in crate::sheet) fn inside(&mut self, range: CellRange) -> Result<Vec<usize>, CellRange> {
        self.refresh(1);
        let mut found = Vec::new();
        self.search(range, &mut |position| found.push(self.rule_of(position)));
        found.sort_unstable();
        found.dedup();
        found.retain(|&at| self.kept(at));
        // A rule that was found has a range, so it has a union.
        let union = |&at: &usize| self.ranges_of(at).iter().copied().reduce(CellRange::union);
        match found
            .iter()
            .filter_map(union)
            .find(|&union| !range.holds(union))
        {
            Some(union) => Err(union),
            None => {
                let number = |&at: &usize| self.rules.get(at).map(|rule| rule.number);
                Ok(found.iter().filter_map(number).collect())
            }
        }
    }

    /// How many rules have an entry.
    #[cfg(test)]
    pub(in crate::sheet) fn held_rules(&self) -> usize {
        self.rules.len()
    }

    /// How many ranges the index has.
    #[cfg(test)]
    pub(in crate::sheet) fn indexed(&self) -> usize {
        self.index.as_ref().map_or(0, Index::len)
    }

    /// Removes the rules of `numbers`, each with a range and not removed
    /// before.
    pub(in crate::sheet) fn remove(&mut self, numbers: &[usize]) {
        for &number in numbers {
            let at = self.entry(number);
            let start = at.map_or(0, |at| self.start_of(at));
            let rule = at.and_then(|at| self.rules.get_mut(at));
            for rule in rule.into_iter() {
                rule.removed = true;
                self.removed_since += rule.end - start;
            }
        }
        self.removed += numbers.len();
    }
}
