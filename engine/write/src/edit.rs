//! [`PackageEdit`]: the changes to make to a package, collected by
//! [`replace`](PackageEdit::replace), [`add`](PackageEdit::add) (`edit/add.rs`) and
//! [`remove`](PackageEdit::remove), and by
//! [`link_external`](PackageEdit::link_external) and
//! [`unlink`](PackageEdit::unlink) (`edit/external.rs`), and written as a new zip by
//! [`finish`](PackageEdit::finish).
//!
//! The calls check what the package already tells (a part is there, a name
//! is free, a relationship's source is known) and keep the changes; nothing
//! is read from a part or written until `finish` (`edit/finish.rs`), which
//! plans the output from them (`edit/plan.rs`). A new relationship gets its
//! `Id` and `Target` when it is added (`edit/link.rs`, `edit/ids.rs`). `finish` rewrites the
//! content types stream (`edit/content_types.rs`) and each Relationships
//! part the edit changes (`edit/relationships.rs`), both with the same walk
//! over the children of the root (`edit/children.rs`). The rewriters given for
//! one part are called one after another, each reading the output of the one
//! before (`edit/finish/context.rs`).

mod add;
mod children;
mod content_types;
mod external;
mod finish;
mod ids;
mod link;
mod names;
mod plan;
mod relationships;

pub use link::{Link, LinkSource};

use crate::error::WriteError;
use crate::part::{PartRewriter, PartWriter};
use ids::LinkIds;
use link::Pending;
use names::{Names, Origin};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use xlsx_graft_package::{ContentType, Package, Part, PartName};

/// A part to add to the package.
pub(crate) struct Added<'r> {
    pub(crate) name: PartName,
    pub(crate) content_type: ContentType,
    pub(crate) writer: Box<dyn PartWriter + 'r>,
}

/// The changes to make to a package, written as a new zip by
/// [`finish`](Self::finish).
///
/// What is written, in the order of the zip it is written to (the
/// crate root says what the zip holds):
///
/// - The entries of the original package, in their order, each copied as it
///   is, unless the edit changes it: a part replaced is written from its
///   rewriters (the first reads the original part, and each later one the
///   output of the one before), a part removed and its Relationships part
///   are left out, and so are the relationships that target a part removed
///   and those [`unlink`](Self::unlink) names.
///   The content types stream and a Relationships part that the edit changes
///   are read and written again with only the change (the bytes outside it
///   as they were).
/// - Then the parts added, in the order they were added, each with an
///   `Override` in the content types stream, then the Relationships parts
///   made for a source that had none, in the order of the first link to it.
///
/// The lifetime `'r` is how long the rewriters and writers the edit holds
/// live, so they may borrow values of the caller's.
pub struct PackageEdit<'r, R> {
    package: Package<R>,
    /// The rewriters, by the index of the zip entry of the part they
    /// rewrite, in the order of the `replace` calls.
    replaced: BTreeMap<usize, Vec<Box<dyn PartRewriter + 'r>>>,
    added: Vec<Added<'r>>,
    /// The relationships to add, in the order of the calls, those that follow
    /// each other with one source together.
    links: Vec<(LinkSource, Vec<Pending>)>,
    /// The `Id`s of the relationships of the package to leave out, by the name
    /// of their Relationships part.
    unlinked: Vec<(PartName, BTreeSet<String>)>,
    /// The `Id`s the sources of the links have.
    ids: LinkIds,
    /// The part names the written package will hold, and which changed.
    names: Names,
}

impl<'r, R: Read + Seek> PackageEdit<'r, R> {
    /// An edit of `package` that changes nothing yet.
    #[must_use]
    pub fn new(package: Package<R>) -> Self {
        let names = Names::of(&package);
        Self {
            package,
            names,
            replaced: BTreeMap::new(),
            added: Vec::new(),
            links: Vec::new(),
            unlinked: Vec::new(),
            ids: LinkIds::default(),
        }
    }

    /// Writes the part `name` with `rewriter`. A part replaced more than
    /// once is written by every rewriter given for it, chained in the order
    /// of the `replace` calls: the first reads the part's original content,
    /// and each later one reads the output of the one before. A rewriter that
    /// refuses the content (or fails) ends the write, and the later ones are
    /// not called.
    ///
    /// The order matters when two sources rewrite the same part. For a part
    /// that [`StructureEdit::apply`](crate::structure::StructureEdit::apply)
    /// rewrites (the parts its documentation lists), call `apply` first and
    /// then the other rewriters, such as a `SheetEdit`.
    ///
    /// The position a later rewriter reports in a diagnostic (an offset, for
    /// example) is a position in what it was given, the output of the
    /// rewriter before it, and not in the original part.
    ///
    /// # Errors
    ///
    /// [`WriteError::PartReserved`] for a Relationships part;
    /// [`WriteError::PartMissing`] when the package has no part of that
    /// name or it was removed.
    pub fn replace(
        &mut self,
        name: &PartName,
        rewriter: Box<dyn PartRewriter + 'r>,
    ) -> Result<(), WriteError> {
        reserved(name)?;
        let entry = self.live_part(name)?.entry();
        self.replaced.entry(entry).or_default().push(rewriter);
        Ok(())
    }

    /// Leaves out the part `name`, its Relationships part, their
    /// `Override`s in the content types stream, and each relationship that
    /// targets the part. A part it targets is kept, whatever else it was
    /// for. Every rewriter given to [`replace`](Self::replace) for the part is
    /// dropped, and so is a link to a part added, from the part removed (the
    /// part added stays, with no relationship from it).
    ///
    /// # Errors
    ///
    /// [`WriteError::PartReserved`] for a Relationships part;
    /// [`WriteError::PartMissing`] when the package has no part of that
    /// name or it was removed; [`WriteError::GraphIncomplete`] when a
    /// Relationships part of the package was not read whole, so
    /// the relationships that target the part are not all known.
    pub fn remove(&mut self, name: &PartName) -> Result<(), WriteError> {
        reserved(name)?;
        let part = self.live_part(name)?;
        let (entry, name) = (part.entry(), part.name().clone());
        if !self.package.graph_complete() {
            return Err(WriteError::GraphIncomplete);
        }
        // The part and its Relationships part are not in the package written.
        self.names.vacate(&name);
        self.names.vacate(&name.relationships_part());
        self.replaced.remove(&entry);
        Ok(())
    }

    /// The package the edit is of, to read a part of it: every `&mut self`
    /// function of [`Package`] is a read (`open_part`, `read_xml_part`,
    /// `read_stream`), so reading through it changes nothing the edit
    /// holds: not the names, the rewriters, the parts added nor the links.
    pub fn package_mut(&mut self) -> &mut Package<R> {
        &mut self.package
    }

    /// The name, as its call spelled it, of the part added by an earlier call
    /// that is equivalent to `name`.
    fn added_part(&self, name: &PartName) -> Option<&PartName> {
        let Some(Origin::Added(at)) = self.names.get(name) else { return None };
        self.added.get(*at).map(|added| &added.name)
    }

    /// The part `name` of the package, unless it was removed.
    fn live_part(&self, name: &PartName) -> Result<&Part, WriteError> {
        let live =
            (self.package.part_named(name)).filter(|p| !self.names.vacated().contains(&p.entry()));
        live.ok_or_else(|| WriteError::PartMissing {
            name: name.to_string(),
        })
    }
}

/// `Err` for a Relationships part's name, which only the edit writes.
fn reserved(name: &PartName) -> Result<(), WriteError> {
    if name.is_relationships() {
        return Err(WriteError::PartReserved {
            name: name.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
