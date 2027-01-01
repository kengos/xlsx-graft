//! Writes the `hyperlinks` of the part with the links removed left out and the
//! links added written before its end.

use super::HyperlinksEdit;
use crate::error::WriteError;
use crate::sheet::edit::apply::Rw;
use crate::sheet::edit::id_prefix::inside;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::pass::through;
use crate::sheet::edit::tag::{name_of, write_end};
use crate::sheet::hyperlinks::write_links;
use crate::sheet::id_prefix::IdPrefix;
use xlsx_graft_xml::events::{BytesStart, Event};

impl HyperlinksEdit {
    /// Whether `child`, a child of the `hyperlinks`, is a `hyperlink` that was
    /// removed; it moves `position`, the number of `hyperlink`s before it, past
    /// any `hyperlink`.
    fn leaves_out(&self, rw: &Rw<'_>, child: &BytesStart<'_>, position: &mut usize) -> bool {
        if !is_main(&rw.resolve_element(child.name()), "hyperlink") {
            return false;
        }
        *position += 1;
        let entry = self.entries.get(*position - 1);
        entry.is_some_and(|entry| entry.removed)
    }

    /// Writes the `hyperlinks` of the part, `start` being its start tag
    /// (`opened`: it has an end tag). Nothing is written for one with no link
    /// left.
    ///
    /// # Errors
    ///
    /// The error of the reader or the writer.
    pub(in crate::sheet::edit) fn stream(
        &self,
        rw: &mut Rw<'_>,
        id: &IdPrefix,
        (start, opened): (BytesStart<'static>, bool),
    ) -> Result<(), WriteError> {
        if self.added.is_empty() && self.removed == self.entries.len() {
            return through(rw, usize::from(opened), false);
        }
        let name = name_of(&start);
        let prefix = name.strip_suffix("hyperlinks").unwrap_or_default();
        let id = &inside(rw, &start, id);
        rw.write(Event::Start(start))?;
        if !opened {
            write_links(rw.output_mut(), prefix, id, &self.added)?;
            return write_end(rw, &name);
        }
        let mut buf = Vec::new();
        let mut position = 0;
        while let Some(event) = rw.next(&mut buf)? {
            match event {
                Event::Start(child) if self.leaves_out(rw, &child, &mut position) => {
                    through(rw, 1, false)?;
                }
                Event::Start(child) => {
                    rw.write(Event::Start(child))?;
                    through(rw, 1, true)?;
                }
                Event::Empty(child) if self.leaves_out(rw, &child, &mut position) => {}
                Event::End(end) => {
                    write_links(rw.output_mut(), prefix, id, &self.added)?;
                    rw.write(Event::End(end))?;
                    break;
                }
                other => rw.write(other)?,
            }
        }
        Ok(())
    }
}
