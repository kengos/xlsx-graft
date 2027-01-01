//! The links of a `SheetEdit`: the `hyperlink`s the part has, those
//! `remove_hyperlinks` removed and those `add_hyperlink` added, and the
//! relationships that nothing names any more. `hyperlinks/stream.rs` writes
//! them.

mod stream;

use super::SheetEdit;
use super::relationship_numbers::Via;
use crate::edit::{LinkSource, PackageEdit};
use crate::error::WriteError;
use crate::sheet::hyperlinks::write_hyperlinks;
use crate::sheet::id_prefix::IdPrefix;
use crate::sheet::{CellRange, Hyperlink};
use std::collections::BTreeSet;
use std::io::{self, Read, Seek, Write};
use xlsx_graft_package::{Part, PartName, Relationship, Target};

/// A `hyperlink` of the part.
#[derive(Debug)]
struct Entry {
    /// Its `ref`; `None` when it cannot be read as a range.
    range: Option<CellRange>,
    via: Via,
    /// Whether `remove_hyperlinks` removed it.
    removed: bool,
}

/// The links of the sheet and what the calls did to them.
#[derive(Debug)]
pub(super) struct HyperlinksEdit {
    /// The `hyperlink`s of the part, in order. A part with more than one
    /// `hyperlinks` cannot be written when a link changes, so the position of a
    /// `hyperlink` is its number among all those of the part.
    entries: Vec<Entry>,
    /// The range and the position of each entry with a range that is not
    /// removed, so that calls for a range look at each of its entries once: made
    /// by the first call that looks for one.
    by_range: Option<BTreeSet<(CellRange, usize)>>,
    /// The numbers of the relationships that something other than a link of the
    /// part names.
    named_elsewhere: BTreeSet<u32>,
    /// How many of `entries` are removed.
    removed: usize,
    added: Vec<Hyperlink>,
}

impl HyperlinksEdit {
    /// `held` is the `ref` of each `hyperlink` of the part and what its `r:id`
    /// names; `named_elsewhere` is the relationships that something else of the
    /// part names.
    pub(super) fn new(held: Vec<(Option<CellRange>, Via)>, named_elsewhere: BTreeSet<u32>) -> Self {
        let entries = held.into_iter().map(|(range, via)| Entry {
            range,
            via,
            removed: false,
        });
        Self {
            entries: entries.collect(),
            named_elsewhere,
            by_range: None,
            removed: 0,
            added: Vec::new(),
        }
    }

    pub(super) fn changed(&self) -> bool {
        self.removed > 0 || !self.added.is_empty()
    }

    /// The entries not removed to look for a range in.
    fn index(&mut self) -> &mut BTreeSet<(CellRange, usize)> {
        let entries = &self.entries;
        self.by_range.get_or_insert_with(|| {
            let positions = (0..).zip(entries);
            (positions.filter_map(|(at, entry)| Some((entry.range?, at)))).collect()
        })
    }

    /// The positions of the entries whose range is `range` and that are not
    /// removed.
    fn kept_at(&mut self, range: CellRange) -> Vec<usize> {
        let same = self.index().range((range, 0)..=(range, usize::MAX));
        same.map(|(_, at)| *at).collect()
    }

    /// Removes the entries whose range is `range`, and returns how many.
    fn remove(&mut self, range: CellRange) -> usize {
        let at = self.kept_at(range);
        for &at in &at {
            self.index().remove(&(range, at));
            let entry = self.entries.get_mut(at);
            entry.into_iter().for_each(|entry| entry.removed = true);
        }
        self.removed = self.removed.saturating_add(at.len());
        at.len()
    }

    /// Writes a new `hyperlinks` of the links added, for a part that has none.
    pub(super) fn write_new(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        id: &IdPrefix,
    ) -> io::Result<()> {
        write_hyperlinks(out, prefix, id, &self.added)
    }

    /// The numbers of the relationships that only links removed use.
    fn released(&self) -> BTreeSet<u32> {
        let numbers = |removed: bool| {
            let held = self.entries.iter().filter(move |e| e.removed == removed);
            held.filter_map(|entry| match entry.via {
                Via::Relationship(number) => Some(number),
                Via::Nothing | Via::Unknown => None,
            })
        };
        let mut released: BTreeSet<u32> = numbers(true).collect();
        if !released.is_empty() {
            for number in numbers(false).chain(self.named_elsewhere.iter().copied()) {
                released.remove(&number);
            }
        }
        released
    }

    /// Leaves out of `edit` the relationships of the sheet `part` that only links
    /// removed use, of those that are links to what is outside the package.
    ///
    /// # Errors
    ///
    /// As [`PackageEdit::unlink`].
    pub(super) fn unlink<R: Read + Seek>(
        &self,
        edit: &mut PackageEdit<'_, R>,
        part: &PartName,
    ) -> Result<(), WriteError> {
        let released = self.released();
        if released.is_empty() {
            return Ok(());
        }
        let package = edit.package_mut();
        let held = (package.part_named(part)).map_or(&[][..], Part::relationships);
        let ids: Vec<String> = ((0..).zip(held))
            .filter(|(at, held)| released.contains(at) && is_external_link(held))
            .map(|(_, held)| held.id().to_owned())
            .collect();
        for id in ids {
            edit.unlink(LinkSource::Part(part.clone()), &id)?;
        }
        Ok(())
    }
}

/// Whether `relationship` is that of a link to what is outside the package.
fn is_external_link(relationship: &Relationship) -> bool {
    let types = [false, true].map(Hyperlink::relationship_type);
    types.contains(&relationship.rel_type()) && matches!(relationship.target(), Target::External(_))
}

impl SheetEdit {
    /// The ranges of the links of the part that were not removed, in the order
    /// of the part. One whose `ref` is not a range is not in the list, nor is
    /// one added.
    pub fn hyperlink_ranges(&self) -> impl Iterator<Item = CellRange> + '_ {
        let kept = self.hyperlinks.entries.iter().filter(|e| !e.removed);
        kept.filter_map(|entry| entry.range)
    }

    /// How many links the sheet holds now: those of the part that were not
    /// removed, whatever their `ref`, and those added.
    #[must_use]
    pub fn hyperlink_count(&self) -> usize {
        let links = &self.hyperlinks;
        (links.entries.len().saturating_sub(links.removed)).saturating_add(links.added.len())
    }

    /// Whether a link of the part with the corners of `range` that was not
    /// removed names a relationship (`r:id`), so that removing it may leave the
    /// relationship with no use.
    pub fn hyperlink_has_relationship(&mut self, range: CellRange) -> bool {
        let at = self.hyperlinks.kept_at(range);
        let mut held = at.iter().filter_map(|&at| self.hyperlinks.entries.get(at));
        held.any(|entry| entry.via != Via::Nothing)
    }

    /// Removes the links of the part with the corners of `range`, and returns
    /// how many. [`apply`](Self::apply) also leaves out of the package the
    /// relationship to what is outside the workbook that nothing of the sheet
    /// names any more. A link that [`add_hyperlink`](Self::add_hyperlink) added is
    /// not removed.
    pub fn remove_hyperlinks(&mut self, range: CellRange) -> usize {
        self.hyperlinks.remove(range)
    }

    /// Adds `link` after the links of the part, in the order of the calls. The
    /// caller makes the relationship of a link to what is outside the workbook,
    /// and compares the range with the others: two links that share a cell are
    /// not refused.
    ///
    /// A part with an `mc:AlternateContent` around its `hyperlinks`, or as a
    /// child of it ([`veiled`](Self::veiled)), is refused
    /// ([`apply`](Self::apply)) once a link is added or removed.
    pub fn add_hyperlink(&mut self, link: Hyperlink) {
        self.hyperlinks.added.push(link);
    }
}

#[cfg(test)]
mod tests;
