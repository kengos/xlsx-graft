//! [`Link`] and [`LinkSource`]: the relationship that is added with a part,
//! its `Id` and `Target`, and the name of the Relationships part that
//! holds it.

use super::names::Origin;
use super::{PackageEdit, reserved};
use crate::error::WriteError;
use std::borrow::Cow;
use std::io::{Read, Seek};
use xlsx_graft_package::{Part, PartName};
use xlsx_graft_xml::is_xml_char;

/// Where a relationship is declared: in the package's own relationships
/// or in those of a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkSource {
    /// The package itself (`/_rels/.rels`).
    Package,
    /// The part of this name, which the package must have or an earlier
    /// [`PackageEdit::add`] of the edit must have added.
    Part(PartName),
}

/// A relationship to a part that is added, as the caller says it: where it
/// is declared and its `Type`. The `Id` and `Target` are made by the edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Where the relationship is declared.
    pub source: LinkSource,
    /// The relationship's `Type`, written as it is given.
    pub rel_type: String,
}

/// A relationship to write, with its `Id` and `Target` settled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pending {
    pub(super) id: String,
    /// The type of an external relationship is most often one the caller has
    /// in a constant, and there can be tens of thousands.
    pub(super) rel_type: Cow<'static, str>,
    pub(super) target: Destination,
}

/// What a relationship to write points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Destination {
    /// A part: the reference to it, relative to the source's folder.
    Part(String),
    /// Something outside the package: the `Target` of a relationship with
    /// `TargetMode="External"`, as the caller gave it.
    External(String),
}

impl Destination {
    /// The `Target` of the relationship.
    pub(super) fn target(&self) -> &str {
        match self {
            Self::Part(reference) | Self::External(reference) => reference,
        }
    }
}

impl LinkSource {
    /// The name of the Relationships part that holds the relationships of
    /// this source (§6.5.2.2).
    pub(super) fn rels_part(&self) -> PartName {
        match self {
            Self::Package => PartName::package_relationships(),
            Self::Part(name) => name.relationships_part(),
        }
    }

    /// The folders the source's relative references start from: the part
    /// name's segments but the last; none for the package.
    fn folders(&self) -> Vec<&str> {
        match self {
            Self::Package => Vec::new(),
            Self::Part(name) => segments(split(name.as_str()).0),
        }
    }
}

impl<R: Read + Seek> PackageEdit<'_, R> {
    /// The relationship `link` to the part `target`, with the `Id` and
    /// `Target` it gets, and its source.
    pub(super) fn pending(
        &mut self,
        link: Link,
        target: &PartName,
    ) -> Result<(LinkSource, Pending), WriteError> {
        let to = |source: &LinkSource| Destination::Part(relative(source, target));
        self.settled(link.source, link.rel_type.into(), to)
    }

    /// A relationship of `source` of the type `rel_type` to what `target` makes
    /// of the source, with the `Id` it gets, and its source.
    pub(super) fn settled(
        &mut self,
        source: LinkSource,
        rel_type: Cow<'static, str>,
        target: impl FnOnce(&LinkSource) -> Destination,
    ) -> Result<(LinkSource, Pending), WriteError> {
        // `XmlRewriter::write` writes the type into XML and does not check its
        // characters.
        if !rel_type.chars().all(is_xml_char) {
            return Err(WriteError::RelationshipTypeInvalid {
                rel_type: rel_type.into_owned(),
            });
        }
        let source = self.link_source(source)?;
        // A part added by an earlier call has no relationships in the package.
        let existing = match &source {
            LinkSource::Package => self.package.relationships(),
            LinkSource::Part(name) => {
                (self.package.part_named(name)).map_or(&[][..], Part::relationships)
            }
        };
        let pending = Pending {
            id: self.ids.free(&source, existing),
            rel_type,
            target: target(&source),
        };
        Ok((source, pending))
    }

    /// The name of the Relationships part that a relationship of `source`
    /// makes, unless the table of names holds one: a part of the package, or one
    /// made by an earlier call. For any other row under that name (an entry the
    /// package refused) the name is taken again, so `occupy` refuses it with
    /// `PartExists`. That is not reached with the package reader as it is: an
    /// `Occupied` Relationships part makes `relationships_known` false, so
    /// [`settled`](Self::settled) returns `RelationshipsUnknown` first.
    pub(super) fn made_for(&self, source: &LinkSource) -> Option<(PartName, Origin)> {
        let rels = source.rels_part();
        let held = matches!(
            self.names.get(&rels),
            Some(Origin::Original(_) | Origin::NewRelationships(_))
        );
        (!held).then(|| (rels, Origin::NewRelationships(source.clone())))
    }

    /// Holds `pending`, whose names are taken, with the others of its source
    /// that came right before it.
    pub(super) fn hold_link(&mut self, source: LinkSource, pending: Pending) {
        self.ids.take(&source);
        match self.links.last_mut() {
            Some((last, links)) if *last == source => links.push(pending),
            _ => self.links.push((source, vec![pending])),
        }
    }

    /// `source` as the package, or the call that added it, spells it, so one
    /// part is one source whatever the letter case the caller wrote, once it is
    /// known to be there with all of its relationships known.
    pub(super) fn link_source(&self, source: LinkSource) -> Result<LinkSource, WriteError> {
        let (source, known) = match source {
            LinkSource::Package => (LinkSource::Package, self.package.relationships_known()),
            LinkSource::Part(name) => {
                // A Relationships part has no relationships (§6.5.2.1).
                reserved(&name)?;
                if let Some(added) = self.added_part(&name) {
                    (LinkSource::Part(added.clone()), true)
                } else {
                    let part = self.live_part(&name)?;
                    let source = LinkSource::Part(part.name().clone());
                    (source, part.relationships_known())
                }
            }
        };
        if !known {
            let name = match &source {
                LinkSource::Package => PartName::package_relationships().to_string(),
                LinkSource::Part(name) => name.to_string(),
            };
            return Err(WriteError::RelationshipsUnknown { name });
        }
        Ok(source)
    }
}

/// The folder of a part name (`/xl` for `/xl/workbook.xml`, empty for a
/// part at the root) and its last segment.
fn split(name: &str) -> (&str, &str) {
    name.rsplit_once('/').unwrap_or(("", name))
}

/// The segments of a path that starts with `/` or is empty.
fn segments(path: &str) -> Vec<&str> {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .collect()
}

/// `target` as a relative reference from the folder of `source`
/// (RFC 3986 §4.2): the part name without the folders they share, after one
/// `..` for each folder of the source not shared. The name stays in its IRI
/// form. A first segment with a `:` would read as a URI scheme, so it is
/// written after `./`.
pub(super) fn relative(source: &LinkSource, target: &PartName) -> String {
    let from = source.folders();
    let (folder, _) = split(target.as_str());
    let to = segments(folder);
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let all = segments(target.as_str());
    let mut parts: Vec<&str> = vec![".."; from.len().saturating_sub(shared)];
    parts.extend(all.get(shared..).unwrap_or_default());
    let reference = parts.join("/");
    let scheme = parts.first().is_some_and(|first| first.contains(':'));
    if scheme {
        return format!("./{reference}");
    }
    reference
}
