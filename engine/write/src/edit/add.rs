//! [`PackageEdit::add`]: a part to add and the relationship to it, once the
//! names they take are known to be free.

use super::link::{Link, Pending};
use super::names::Origin;
use super::{Added, PackageEdit, reserved};
use crate::error::WriteError;
use crate::part::PartWriter;
use std::io::{Read, Seek};
use xlsx_graft_package::{ContentType, PartName, Presence};

impl<'r, R: Read + Seek> PackageEdit<'r, R> {
    /// Adds a part `name` of `content_type`, written by `writer`, and
    /// with `link` a relationship to it from the link's source.
    ///
    /// Returns the `Id` of the relationship added, `rId` and the least
    /// number that no relationship of its source has, and none added by an
    /// earlier call. The `Target` is the part's name relative to the source.
    /// The content type is written as an `Override`, whether or not a
    /// `Default` gives the part the same type, and any `Override` of the
    /// stream for the name is replaced by it.
    ///
    /// A name of a part removed in this edit cannot be added again: use
    /// [`replace`](Self::replace) to give the part new content.
    ///
    /// Nothing changes when the call returns an error.
    ///
    /// # Errors
    ///
    /// [`WriteError::PartReserved`] for a Relationships part's name.
    ///
    /// [`WriteError::PartExists`] when a name the call would take is not free.
    /// The names are the part's and, for a `link` whose source has no
    /// Relationships part, the name of the one that would be made; `name` of
    /// the error is the first of them that is refused. One is refused when it
    /// is equivalent to a name the written package would hold, ASCII letter
    /// case aside, or is a folder of one or has one as its folder
    /// (`/a/b.xml/c.xml` and `/a/b.xml`; ECMA-376-2:2021 §6.2.2.3): the names
    /// of the package's parts, of the entries it refused for their names, of
    /// the parts added and of the Relationships parts to be made. The name of
    /// a part removed is refused too, and so is a part whose own
    /// Relationships part's name (`/<folder>/_rels/<name>.rels`) is a name of
    /// the package already, since that part would be its relationships;
    /// `name` of the error is then that Relationships part's name.
    ///
    /// For `link`: [`WriteError::PartMissing`] when its source part was
    /// removed, or is neither in the package nor added by an earlier call,
    /// [`WriteError::PartReserved`] when its
    /// source is a Relationships part,
    /// [`WriteError::RelationshipTypeInvalid`] when its `rel_type` has a
    /// character XML does not allow, and
    /// [`WriteError::RelationshipsUnknown`] when the relationships of its
    /// source are not all known.
    pub fn add(
        &mut self,
        name: PartName,
        content_type: ContentType,
        writer: Box<dyn PartWriter + 'r>,
        link: Option<Link>,
    ) -> Result<Option<String>, WriteError> {
        let part = Added {
            name,
            content_type,
            writer,
        };
        if let Some(link) = link {
            return self.add_linked(part, link).map(Some);
        }
        self.addable(&part.name)?;
        self.hold(part, None)?;
        Ok(None)
    }

    /// Adds `part` with the relationship `link` to it, as [`add`](Self::add)
    /// says, and returns the `Id` of the relationship.
    pub(crate) fn add_linked(&mut self, part: Added<'r>, link: Link) -> Result<String, WriteError> {
        self.addable(&part.name)?;
        let pending = self.pending(link, &part.name)?;
        let id = pending.id.clone();
        self.hold(part, Some(pending))?;
        Ok(id)
    }

    /// Refuses `name` for a part to add when the package has a part of that
    /// name, or a name that would be the part's Relationships part.
    fn addable(&self, name: &PartName) -> Result<(), WriteError> {
        reserved(name)?;
        // A part of the package, whether or not this edit removed it: the
        // table of names no longer holds the name of a part removed, and a
        // removed part's name cannot be added again. A name the package
        // refused an entry for is an `Occupied` row of the table, which
        // `occupy` refuses.
        if matches!(self.package.find(name), Presence::Part(_)) {
            return Err(WriteError::PartExists {
                name: name.to_string(),
            });
        }
        // Refuses the part when the table holds the name of its own
        // Relationships part (`/<folder>/_rels/<name>.rels`): the package
        // written would read that part as the relationships of this part,
        // which the caller did not ask for.
        let rels = name.relationships_part();
        if self.names.get(&rels).is_some() {
            return Err(WriteError::PartExists {
                name: rels.to_string(),
            });
        }
        Ok(())
    }

    /// Takes the names of `part` and of the Relationships part that `pending`,
    /// the relationship to it, makes, and holds both. Nothing changes when a
    /// name is not free.
    fn hold(&mut self, part: Added<'r>, pending: Option<Pending>) -> Result<(), WriteError> {
        let mut taking = vec![(part.name.clone(), Origin::Added(self.added.len()))];
        if let Some(pending) = &pending {
            // A link writes to the Relationships part of its source when the
            // table holds one that is a part of the package or was made by an
            // earlier link. For any other row under that name (an entry the
            // package refused) `add` takes the name again, so `occupy` refuses
            // it with `PartExists`. The refusal by `occupy` is not reached
            // with the package reader as it is: an `Occupied` Relationships
            // part makes `relationships_known` false, so `pending` returns
            // `RelationshipsUnknown` first.
            let rels = pending.source.rels_part();
            let held = matches!(
                self.names.get(&rels),
                Some(Origin::Original(_) | Origin::NewRelationships(_))
            );
            if !held {
                let made = Origin::NewRelationships(pending.source.clone());
                taking.push((rels, made));
            }
        }
        self.names.occupy(taking)?;
        if let Some(pending) = pending {
            self.ids.take(&pending.source, &pending.id);
            self.links.push(pending);
        }
        self.added.push(part);
        Ok(())
    }
}
