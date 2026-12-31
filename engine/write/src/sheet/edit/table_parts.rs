//! The `tablePart`s a `SheetEdit` adds to the `tableParts` of the part, or to
//! a new one: `add_table_parts`.

use super::SheetEdit;
use super::apply::Rw;
use super::pass::through;
use super::tag::{attribute, name_of, retag, write_end};
use super::wrapped::WrappedChild;
use crate::error::WriteError;
use crate::sheet::WorksheetChild;
use crate::sheet::table_parts::{IdAttribute, write_each, write_table_parts};
use crate::structure::{MAIN, RELATIONSHIPS};
use std::io::{self, Write};
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::name::{Namespace, ResolveResult};

/// The prefixes the root of the part declares for the namespace of
/// relationships of its flavor.
#[derive(Debug, Default)]
pub(super) struct IdPrefixes {
    /// The namespace of relationships: Strict for a root in the Strict main
    /// namespace, else Transitional.
    namespace: &'static str,
    prefixes: Vec<String>,
}

impl IdPrefixes {
    /// The prefixes the root `root`, whose name is in `main`, declares.
    pub(super) fn of(main: &ResolveResult<'_>, root: &BytesStart<'_>) -> Self {
        let [_, strict] = MAIN;
        let [transitional, strict_relationships] = RELATIONSHIPS;
        let is_strict = matches!(main, ResolveResult::Bound(Namespace(ns)) if *ns == strict);
        let mut found = Self {
            namespace: if is_strict {
                strict_relationships
            } else {
                transitional
            },
            prefixes: Vec::new(),
        };
        found.declared_by(root);
        found
    }

    /// Takes the declarations of `start`, an element inside the root, over
    /// those that hold outside it.
    fn declared_by(&mut self, start: &BytesStart<'_>) {
        for declared in start.attributes().flatten() {
            if let Some(prefix) = declared.key.as_ref().strip_prefix("xmlns:") {
                self.prefixes.retain(|kept| kept != prefix);
                let value = attribute(start, declared.key.as_ref());
                if value.as_deref() == Some(self.namespace) {
                    self.prefixes.push(prefix.to_owned());
                }
            }
        }
    }

    /// How a `tablePart` whose name has the prefix `element` (with its `:`, or
    /// empty) writes the `Id` of its relationship: with a prefix declared
    /// already, or else with one it declares, which is not `element`, since a
    /// declaration holds for the name of its own element too.
    fn attribute(&self, element: &str) -> IdAttribute {
        match self.prefixes.first() {
            Some(prefix) => IdAttribute {
                prefix: prefix.clone(),
                declares: None,
            },
            None => IdAttribute {
                prefix: (if element == "r:" { "rel" } else { "r" }).to_owned(),
                declares: Some(self.namespace),
            },
        }
    }
}

/// What the part has of the tables of the sheet, and what the calls added.
#[derive(Debug, Default)]
pub(super) struct TablePartsEdit {
    /// How many `tablePart`s the `tableParts` of the part has.
    pub(super) count: usize,
    /// The first `tableParts` that is in place of a child of the root in a
    /// branch of an `mc:AlternateContent`.
    pub(super) wrapped: Option<WrappedChild>,
    /// The `Id`s of the relationships of the tables added.
    added: Vec<String>,
}

impl TablePartsEdit {
    /// Whether a call added a table.
    pub(super) fn changed(&self) -> bool {
        !self.added.is_empty()
    }

    /// The kind the part is refused for at the `mc:AlternateContent` that is
    /// the `number`th among the children of the root: a table was added, and a
    /// `tableParts` is in this wrapper, so a new `tableParts` would be a second
    /// one.
    pub(super) fn refused_at(&self, number: usize) -> Option<WorksheetChild> {
        let wrapped = self.wrapped.filter(|_| self.changed())?;
        (wrapped.wrapper == number).then_some(wrapped.kind)
    }

    /// Writes a new `tableParts`, for a part that has none.
    pub(super) fn write_new(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        prefixes: &IdPrefixes,
    ) -> io::Result<()> {
        write_table_parts(out, prefix, &prefixes.attribute(prefix), &self.added)
    }

    /// Writes the `tableParts` of the part, `start` being its start tag
    /// (`opened`: it has an end tag), with the tables added written before its
    /// end and its `count` set to the number of `tablePart`s written.
    ///
    /// # Errors
    ///
    /// The error of the reader or the writer.
    pub(super) fn stream(
        &self,
        rw: &mut Rw<'_>,
        prefixes: &mut IdPrefixes,
        (start, opened): (BytesStart<'static>, bool),
    ) -> Result<(), WriteError> {
        prefixes.declared_by(&start);
        let name = name_of(&start);
        let prefix =
            (name.split_once(':')).map_or(String::new(), |(prefix, _)| format!("{prefix}:"));
        let id = prefixes.attribute(&prefix);
        let count = self.count.saturating_add(self.added.len());
        rw.write(Event::Start(retag(
            &start,
            &[("count", Some(count.to_string()))],
        )))?;
        if !opened {
            write_each(rw.output_mut(), &prefix, &id, &self.added)?;
            return write_end(rw, &name);
        }
        let mut buf = Vec::new();
        while let Some(event) = rw.next(&mut buf)? {
            match event {
                Event::Start(child) => {
                    rw.write(Event::Start(child))?;
                    through(rw, 1, true)?;
                }
                Event::End(end) => {
                    write_each(rw.output_mut(), &prefix, &id, &self.added)?;
                    rw.write(Event::End(end))?;
                    break;
                }
                other => rw.write(other)?,
            }
        }
        Ok(())
    }
}

impl SheetEdit {
    /// Adds to the sheet the tables whose parts the relationships `ids` of the
    /// worksheet part target, in this order, after those it has.
    /// [`TableParts::add`](crate::table::TableParts::add) adds a table part to
    /// the package and gives the `Id` of its relationship. Several calls add
    /// up, and no `ids` changes nothing.
    ///
    /// This is the `tableParts` alone: the caller writes the names of the
    /// columns in the cells of the header ([`set_cell`](Self::set_cell)) and
    /// keeps the range of the table off the other [`tables`](Self::tables), the
    /// [`merged_ranges`](Self::merged_ranges) and the
    /// [`auto_filter_ranges`](Self::auto_filter_ranges) of the sheet, which
    /// this does not check.
    ///
    /// A part whose `tableParts` is inside an `mc:AlternateContent` that is a
    /// child of the root, in any of its branches, is refused when the edit is
    /// written: see "A part that is refused" of [`apply`](Self::apply).
    pub fn add_table_parts(&mut self, ids: impl IntoIterator<Item = String>) {
        self.table_parts.added.extend(ids);
    }
}
