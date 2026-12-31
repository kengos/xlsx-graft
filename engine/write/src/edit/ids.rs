//! [`LinkIds`]: the `Id`s the relationships of each source have, so that a new
//! relationship gets a free one without reading those of its source again.

use super::link::LinkSource;
use std::collections::{BTreeSet, HashMap};
use xlsx_graft_package::Relationship;

/// The `Id`s of the sources a link was made for, by the key of the name of the
/// source's Relationships part. Nothing frees an `Id` during an edit: that of a
/// relationship to a part removed stays taken, though the relationship is left
/// out, and a part removed is no source any more.
#[derive(Default)]
pub(super) struct LinkIds {
    sources: HashMap<String, SourceIds>,
}

/// The `Id`s of one source.
struct SourceIds {
    taken: BTreeSet<String>,
    /// The number to look for a free `Id` from: `taken` has every one below.
    next: usize,
}

impl LinkIds {
    /// The `Id` of a new relationship of `source`: `rId` and the least number
    /// that none of its relationships has, neither one of `existing`, those the
    /// source has in the package, nor one [`take`](Self::take) took. It stays
    /// free until it is taken.
    pub(super) fn free(&mut self, source: &LinkSource, existing: &[Relationship]) -> String {
        let ids = (self.sources.entry(key(source))).or_insert_with(|| SourceIds {
            taken: existing.iter().map(|held| held.id().to_owned()).collect(),
            next: 1,
        });
        // Each `Id` taken rules out at most one number, so one of these is free.
        let last = ids.next.saturating_add(ids.taken.len());
        let id = |number: usize| format!("rId{number}");
        let free = (ids.next..=last).find(|&number| !ids.taken.contains(&id(number)));
        ids.next = free.unwrap_or(last);
        id(ids.next)
    }

    /// Takes `id`, which [`free`](Self::free) gave for `source`.
    pub(super) fn take(&mut self, source: &LinkSource, id: &str) {
        let ids = self.sources.get_mut(&key(source));
        ids.map(|ids| ids.taken.insert(id.to_owned()));
    }
}

/// The key of `source`: that of the name of its Relationships part.
fn key(source: &LinkSource) -> String {
    source.rels_part().key().to_owned()
}
