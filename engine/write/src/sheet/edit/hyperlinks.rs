//! The links of a `SheetEdit`: the `hyperlink`s the part has, those
//! `remove_hyperlinks` removed and those `add_hyperlink` added, and the
//! relationships that no link uses any more. `hyperlinks/stream.rs` writes
//! them.

mod stream;

use super::SheetEdit;
use crate::edit::{LinkSource, PackageEdit};
use crate::error::WriteError;
use crate::sheet::hyperlinks::write_hyperlinks;
use crate::sheet::id_prefix::IdPrefix;
use crate::sheet::{CellRange, Hyperlink};
use std::collections::{BTreeSet, HashMap};
use std::io::{self, Read, Seek, Write};
use xlsx_graft_package::{Part, PartName, Relationship, Target};

/// What the `r:id` of a `hyperlink` of the part names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    /// It has no `r:id`.
    Nothing,
    /// The relationship of this number among those of the sheet.
    Relationship(u32),
    /// No relationship of the sheet that was read.
    Unknown,
}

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
    /// The positions of the entries with a range, in the order of their ranges:
    /// made by the first call that looks for one.
    by_range: Option<Vec<usize>>,
    /// How many of `entries` are removed.
    removed: usize,
    added: Vec<Hyperlink>,
}

impl HyperlinksEdit {
    /// `held` is the `ref` and the `r:id` of each `hyperlink` of the part, whose
    /// relationships are `relationships`.
    pub(super) fn new(
        held: Vec<(Option<CellRange>, Option<String>)>,
        relationships: &[Relationship],
    ) -> Self {
        let mut numbers: HashMap<&str, u32> = HashMap::new();
        if !held.is_empty() {
            numbers.extend((0..).zip(relationships).map(|(at, held)| (held.id(), at)));
        }
        let via = |id: Option<String>| match id {
            None => Via::Nothing,
            Some(id) => {
                (numbers.get(id.as_str())).map_or(Via::Unknown, |&at| Via::Relationship(at))
            }
        };
        let entries = held.into_iter().map(|(range, id)| Entry {
            range,
            via: via(id),
            removed: false,
        });
        Self {
            entries: entries.collect(),
            by_range: None,
            removed: 0,
            added: Vec::new(),
        }
    }

    pub(super) fn changed(&self) -> bool {
        self.removed > 0 || !self.added.is_empty()
    }

    /// The positions of the entries whose range is `range` and that are not
    /// removed.
    fn kept_at(&mut self, range: CellRange) -> Vec<usize> {
        let entries = &self.entries;
        let range_at = |at: usize| entries.get(at).and_then(|entry| entry.range);
        let sorted = self.by_range.get_or_insert_with(|| {
            let mut positions: Vec<usize> = (0..entries.len())
                .filter(|&at| range_at(at).is_some())
                .collect();
            positions.sort_by_key(|&at| range_at(at));
            positions
        });
        let first = sorted.partition_point(|&at| range_at(at) < Some(range));
        let same = (sorted.get(first..).unwrap_or_default().iter())
            .take_while(|&&at| range_at(at) == Some(range));
        same.copied()
            .filter(|&at| entries.get(at).is_some_and(|entry| !entry.removed))
            .collect()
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
            for number in numbers(false) {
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
    /// relationship to what is outside the workbook that no link of the sheet
    /// uses any more. A link that [`add_hyperlink`](Self::add_hyperlink) added is
    /// not removed.
    pub fn remove_hyperlinks(&mut self, range: CellRange) -> usize {
        let at = self.hyperlinks.kept_at(range);
        for &at in &at {
            let entry = self.hyperlinks.entries.get_mut(at);
            entry.into_iter().for_each(|entry| entry.removed = true);
        }
        self.hyperlinks.removed = self.hyperlinks.removed.saturating_add(at.len());
        at.len()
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
