//! [`PackageEdit::link_external`] and [`PackageEdit::unlink`]: a relationship
//! to something outside the package added to a part or the package, and one of
//! the package left out.

use super::PackageEdit;
use super::link::{Destination, LinkSource};
use crate::error::WriteError;
use std::borrow::Cow;
use std::io::{Read, Seek};
use xlsx_graft_xml::is_xml_char;

impl<R: Read + Seek> PackageEdit<'_, R> {
    /// Adds a relationship of `source` of the type `rel_type` to `target`,
    /// outside the package (`TargetMode="External"`), and returns its `Id`, as
    /// [`add`](Self::add) gives one.
    ///
    /// `target` is written as it is, but for what XML needs escaped. The call
    /// does not check that it is a URI.
    ///
    /// Nothing changes when the call returns an error.
    ///
    /// # Errors
    ///
    /// [`WriteError::RelationshipTargetInvalid`] when `target` is empty or has
    /// a character XML does not allow. For the rest, as [`add`](Self::add) says
    /// for its `link`, with [`WriteError::PartExists`] for the name of the
    /// Relationships part alone.
    pub fn link_external(
        &mut self,
        source: LinkSource,
        rel_type: impl Into<Cow<'static, str>>,
        target: String,
    ) -> Result<String, WriteError> {
        if target.is_empty() || !target.chars().all(is_xml_char) {
            return Err(WriteError::RelationshipTargetInvalid { target });
        }
        let to = |_: &LinkSource| Destination::External(target);
        let (source, pending) = self.settled(source, rel_type.into(), to)?;
        let made = self.made_for(&source);
        self.names.occupy(made.into_iter().collect())?;
        let id = pending.id.clone();
        self.hold_link(source, pending);
        Ok(id)
    }

    /// Leaves out the relationship `id` that `source` has in the package,
    /// whatever it targets. What it targets is kept. The `Id` is not given to a
    /// relationship added.
    ///
    /// An `id` that no relationship of the source has in the package, such as
    /// one an earlier call added, changes nothing.
    ///
    /// # Errors
    ///
    /// For `source`, as [`add`](Self::add) says for the source of its `link`.
    pub fn unlink(&mut self, source: LinkSource, id: &str) -> Result<(), WriteError> {
        let rels = self.link_source(source)?.rels_part();
        match self.unlinked.last_mut() {
            Some((last, ids)) if *last == rels => {
                ids.insert(id.to_owned());
            }
            _ => self.unlinked.push((rels, [id.to_owned()].into())),
        }
        Ok(())
    }
}
