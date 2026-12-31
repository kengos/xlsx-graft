//! The `tablePart`s a `SheetEdit` adds, one for each table part linked to the
//! sheet: they are written before the end of the `tableParts` the part has,
//! whose `count` is corrected, or in a new one.

use super::SheetEdit;
use super::apply::Rw;
use super::name::is_strict;
use super::pass::through;
use super::tag::{attribute, name_of, retag, write_end};
use crate::error::WriteError;
use crate::sheet::table_parts::{IdPrefix, write_parts, write_table_parts};
use crate::structure::{RELATIONSHIPS, flavor};
use std::io::{self, Write};
use xlsx_graft_xml::events::{BytesStart, Event};

/// The `add_table_part` calls and what the part had.
#[derive(Debug)]
pub(super) struct TablePartsEdit {
    /// How many `tablePart`s the `tableParts` of the part has.
    held: usize,
    /// The relationship `Id`s added, in the order of the calls.
    added: Vec<String>,
}

impl TablePartsEdit {
    /// `held` is how many `tablePart`s the `tableParts` of the root has.
    pub(super) fn new(held: usize) -> Self {
        Self {
            held,
            added: Vec::new(),
        }
    }

    /// Whether a call added a `tablePart`.
    pub(super) fn changed(&self) -> bool {
        !self.added.is_empty()
    }

    /// Writes a new `tableParts`, for a part that has none.
    pub(super) fn write_new(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        id: &IdPrefix,
    ) -> io::Result<()> {
        write_table_parts(out, prefix, id, &self.added)
    }

    /// Writes the `tableParts` of the part, `start` being its start tag
    /// (`opened`: it has an end tag), with the `tablePart`s added before its
    /// end and its `count` set to the number written.
    ///
    /// # Errors
    ///
    /// The error of the reader or the writer.
    pub(super) fn stream(
        &self,
        rw: &mut Rw<'_>,
        id: &IdPrefix,
        (start, opened): (BytesStart<'static>, bool),
    ) -> Result<(), WriteError> {
        let name = name_of(&start);
        let prefix = name.strip_suffix("tableParts").unwrap_or_default();
        // The start tag may give the prefix another namespace.
        let rebound = attribute(&start, &format!("xmlns:{}", id.prefix)).is_some();
        let own = IdPrefix::declaring(namespace(rw, &start));
        let id = if rebound { &own } else { id };
        let count = self.held.saturating_add(self.added.len());
        rw.write(Event::Start(retag(
            &start,
            &[("count", Some(count.to_string()))],
        )))?;
        if !opened {
            write_parts(rw.output_mut(), prefix, id, &self.added)?;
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
                    write_parts(rw.output_mut(), prefix, id, &self.added)?;
                    rw.write(Event::End(end))?;
                    break;
                }
                other => rw.write(other)?,
            }
        }
        Ok(())
    }
}

/// The namespace of the relationships of the flavor (Transitional or Strict)
/// `element`, an element of the main namespace, is in.
fn namespace(rw: &Rw<'_>, element: &BytesStart<'_>) -> &'static str {
    let strict = is_strict(&rw.resolve_element(element.name()));
    RELATIONSHIPS.get(flavor(strict)).copied().unwrap_or("")
}

/// The prefix `root`, the root of the part, binds to the namespace of the
/// relationships of its flavor; `r`, which each `tablePart` declares, when it
/// binds none.
pub(super) fn id_prefix(rw: &Rw<'_>, root: &BytesStart<'_>) -> IdPrefix {
    let namespace = namespace(rw, root);
    let keys: Vec<String> = (root.attributes().flatten())
        .map(|attribute| attribute.key.as_ref().to_owned())
        .collect();
    let bound = (keys.iter()).find_map(|key| {
        let prefix = key.strip_prefix("xmlns:")?;
        (attribute(root, key).as_deref() == Some(namespace)).then(|| prefix.to_owned())
    });
    bound.map_or(IdPrefix::declaring(namespace), |prefix| IdPrefix {
        prefix,
        declare: None,
    })
}

impl SheetEdit {
    /// Gives the sheet the table whose part the relationship `relationship_id`
    /// of the sheet targets, the `Id` that
    /// [`TableParts::add`](crate::table::TableParts::add) returned: a
    /// `tablePart` is added to the `tableParts` of the part, or to a new one.
    /// A part with an `mc:AlternateContent` around its `autoFilter`, or around or
    /// inside its `tableParts`, `mergeCells` or `sheetData`
    /// ([`veiled`](Self::veiled)), is refused ([`apply`](Self::apply)): what is
    /// there is not in [`filter_range`](Self::filter_range) or
    /// [`merged_ranges`](Self::merged_ranges), which the caller compares the
    /// table with, nor in [`last_row`](Self::last_row).
    /// The header cells of the table are written by the caller, and the
    /// table is not in [`table_ranges`](Self::table_ranges) or
    /// [`table_headers`](Self::table_headers), which are what the part had.
    pub fn add_table_part(&mut self, relationship_id: String) {
        self.table_parts.added.push(relationship_id);
    }
}
