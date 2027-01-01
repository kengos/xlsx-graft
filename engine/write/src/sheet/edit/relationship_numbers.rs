//! [`RelationshipNumbers`]: which relationship of the sheet an attribute of its
//! part names, by its number among them, so that the text of the attribute is
//! not kept.

use super::tag::attribute;
use crate::structure::{in_relationships, is_relationship_id};
use std::collections::{BTreeSet, HashMap};
use std::io::BufRead;
use xlsx_graft_package::Relationship;
use xlsx_graft_xml::XmlStreamReader;
use xlsx_graft_xml::events::BytesStart;

/// What the `r:id` of an element names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Via {
    /// It has no `r:id`.
    Nothing,
    /// The relationship of this number among those of the sheet.
    Relationship(u32),
    /// No relationship of the sheet that was read.
    Unknown,
}

/// The number of each relationship of a sheet, by its `Id`; the last one of an
/// `Id` that is there twice.
pub(super) struct RelationshipNumbers(HashMap<String, u32>);

impl RelationshipNumbers {
    pub(super) fn new(relationships: &[Relationship]) -> Self {
        let numbered = (0..).zip(relationships);
        Self(
            numbered
                .map(|(n, held)| (held.id().to_owned(), n))
                .collect(),
        )
    }

    /// What the `r:id` of `start`, read by `reader`, names.
    pub(super) fn via<R: BufRead>(
        &self,
        reader: &XmlStreamReader<R>,
        start: &BytesStart<'_>,
    ) -> Via {
        let mut held = start.attributes().flatten();
        let id = held.find(|held| is_relationship_id(&reader.resolve_attribute(held.key)));
        id.map_or(Via::Nothing, |id| {
            let number = attribute(start, id.key.as_ref()).and_then(|id| self.0.get(&id));
            number.map_or(Via::Unknown, |&number| Via::Relationship(number))
        })
    }

    /// Adds to `named` the relationships that the attributes of `start`, read by
    /// `reader`, in the namespace of the relationships name: an `r:id`, an
    /// `r:embed` or another.
    pub(super) fn note<R: BufRead>(
        &self,
        reader: &XmlStreamReader<R>,
        start: &BytesStart<'_>,
        named: &mut BTreeSet<u32>,
    ) {
        // An attribute with no prefix is in no namespace: nothing is looked up
        // for the cells of a sheet, which have none.
        if self.0.is_empty() || !start.attributes_raw().contains(':') {
            return;
        }
        for held in start.attributes().flatten() {
            if in_relationships(&reader.resolve_attribute(held.key).0) {
                let value = attribute(start, held.key.as_ref());
                named.extend(value.and_then(|id| self.0.get(&id)));
            }
        }
    }
}
