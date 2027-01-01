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
    /// Those of the relationships in the package.
    taken: BTreeSet<String>,
    /// The number to look for a free `Id` from: every one below is taken, by
    /// `taken` or by a call of [`take`](LinkIds::take).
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

    /// Takes the `Id` that [`free`](Self::free) gave last for `source`.
    pub(super) fn take(&mut self, source: &LinkSource) {
        let ids = self.sources.get_mut(&key(source));
        ids.into_iter()
            .for_each(|ids| ids.next = ids.next.saturating_add(1));
    }
}

/// The key of `source`: that of the name of its Relationships part.
fn key(source: &LinkSource) -> String {
    source.rels_part().key().to_owned()
}
