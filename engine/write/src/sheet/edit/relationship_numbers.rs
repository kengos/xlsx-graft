//! [`RelationshipNumbers`]: which relationship of the sheet an attribute of its
//! part names, by its number among them, so that the text of the attribute is
//! not kept.

use crate::sheet::Hyperlink;
use crate::structure::{in_relationships, is_relationship_id};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::BufRead;
use xlsx_graft_package::{Relationship, Target};
use xlsx_graft_xml::events::BytesStart;
use xlsx_graft_xml::events::attributes::Attribute;
use xlsx_graft_xml::{XmlStreamReader, XmlVersion};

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
pub(super) struct RelationshipNumbers {
    by_id: HashMap<String, u32>,
    /// The numbers of those that [`is_external_link`], which an edit may take
    /// out.
    external_links: HashSet<u32>,
}

impl RelationshipNumbers {
    pub(super) fn new(relationships: &[Relationship]) -> Self {
        let numbered = || (0..).zip(relationships);
        let external = numbered().filter(|(_, held)| is_external_link(held));
        Self {
            by_id: numbered()
                .map(|(n, held)| (held.id().to_owned(), n))
                .collect(),
            external_links: external.map(|(n, _)| n).collect(),
        }
    }

    /// The number of the relationship that the attribute `held` names.
    fn named_by(&self, held: &Attribute<'_>) -> Option<u32> {
        let id = held.normalized_value(XmlVersion::Implicit1_0);
        self.by_id.get(id.unwrap_or_default().as_ref()).copied()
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
            self.named_by(&id).map_or(Via::Unknown, Via::Relationship)
        })
    }

    /// Adds to `named` the relationships to what is outside the package, of the
    /// type of a link, that the attributes of `start`, read by `reader`, in the
    /// namespace of the relationships name: an `r:id`, an `r:embed` or another.
    /// The others are never taken out.
    pub(super) fn note<R: BufRead>(
        &self,
        reader: &XmlStreamReader<R>,
        start: &BytesStart<'_>,
        named: &mut BTreeSet<u32>,
    ) {
        // An attribute with no prefix is in no namespace: nothing is looked up
        // for the cells of a sheet, which have none.
        if self.external_links.is_empty() || !start.attributes_raw().contains(':') {
            return;
        }
        for held in start.attributes().flatten() {
            if in_relationships(&reader.resolve_attribute(held.key).0) {
                let number = self.named_by(&held);
                named.extend(number.filter(|number| self.external_links.contains(number)));
            }
        }
    }
}

/// Whether `relationship` is that of a link to what is outside the package.
pub(super) fn is_external_link(relationship: &Relationship) -> bool {
    let types = [false, true].map(Hyperlink::relationship_type);
    types.contains(&relationship.rel_type()) && matches!(relationship.target(), Target::External(_))
}
