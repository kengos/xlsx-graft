//! Writes a list of the part with the rules removed left out and the rules
//! added written before its end tag, and its `count` set to the number
//! written. Nothing is written for a list with no rule left. A list with an
//! `mc:AlternateContent` as a child is refused: the rules inside it were not
//! read.

use super::RuleList;
use crate::error::WriteError;
use crate::sheet::edit::apply::Rw;
use crate::sheet::edit::name::{Resolved, is_markup};
use crate::sheet::edit::pass::through;
use crate::sheet::edit::refuse::refuse_named;
use crate::sheet::edit::tag::{name_of, retag, write_end};
use xlsx_graft_xml::events::{BytesStart, Event};

/// How the rules added are written into a list.
#[derive(Debug, Clone, Copy)]
pub(in crate::sheet::edit) struct AddedForm<'a> {
    /// The length of the name of the rule's element.
    pub(in crate::sheet::edit) name_length: usize,
    /// The namespace declarations each element needs there, or `""`.
    pub(in crate::sheet::edit) declarations: &'a str,
}

impl AddedForm<'_> {
    /// Each element written as it is held, with no declaration, so the length
    /// of the name is not used.
    pub(in crate::sheet::edit) const AS_HELD: Self = Self {
        name_length: 0,
        declarations: "",
    };
}

/// Refuses `child`, a child of the list `list`, when it is an
/// `mc:AlternateContent`.
fn refuse_alternate_content(
    rw: &Rw<'_>,
    list: &str,
    child: &BytesStart<'_>,
) -> Result<(), WriteError> {
    if is_markup(&rw.resolve_element(child.name()), "AlternateContent") {
        return Err(refuse_named(rw.offset(), list));
    }
    Ok(())
}

/// Reads the list `list` whose start tag was read (`opened`: it has an end
/// tag) and writes nothing.
///
/// # Errors
///
/// The error of the reader, and [`WriteError::Invalid`] for an
/// `mc:AlternateContent` that is a child of the list.
pub(in crate::sheet::edit) fn leave_out(
    rw: &mut Rw<'_>,
    list: &str,
    opened: bool,
) -> Result<(), WriteError> {
    let mut buf = Vec::new();
    while opened && let Some(event) = rw.next(&mut buf)? {
        match event {
            Event::Start(child) => {
                refuse_alternate_content(rw, list, &child)?;
                through(rw, 1, false)?;
            }
            Event::Empty(child) => refuse_alternate_content(rw, list, &child)?,
            Event::End(_) => break,
            _ => {}
        }
    }
    Ok(())
}

impl RuleList {
    /// Whether `child`, a child of the list, is a rule that was removed.
    /// `position` is the number of rules read before `child`; it is raised by
    /// one when `child` is a rule.
    fn leaves_out(
        &self,
        rw: &Rw<'_>,
        is_item: impl Fn(&Resolved<'_, '_>) -> bool,
        child: &BytesStart<'_>,
        position: &mut usize,
    ) -> bool {
        if !is_item(&rw.resolve_element(child.name())) {
            return false;
        }
        *position += 1;
        self.part.is_removed(*position - 1)
    }

    /// Writes the list `start` of the part, of the local name `list` (`opened`:
    /// it has an end tag). `is_item` says whether a name is that of a rule of
    /// the list.
    ///
    /// # Errors
    ///
    /// The error of the reader or the writer, [`WriteError::Invalid`] for an
    /// `mc:AlternateContent` that is a child of the list, and
    /// [`WriteError::Spool`] when the scratch storage cannot be read.
    pub(in crate::sheet::edit) fn stream(
        &mut self,
        rw: &mut Rw<'_>,
        (list, is_item): (&str, impl Fn(&Resolved<'_, '_>) -> bool + Copy),
        (start, opened): (BytesStart<'static>, bool),
        added: AddedForm<'_>,
    ) -> Result<(), WriteError> {
        let count = self.count();
        if count == 0 {
            return leave_out(rw, list, opened);
        }
        let counted = retag(&start, &[("count", Some(count.to_string()))]);
        rw.write(Event::Start(counted))?;
        let mut buf = Vec::new();
        let mut position = 0;
        while opened && let Some(event) = rw.next(&mut buf)? {
            match event {
                Event::Start(child) => {
                    refuse_alternate_content(rw, list, &child)?;
                    if self.leaves_out(rw, is_item, &child, &mut position) {
                        through(rw, 1, false)?;
                    } else {
                        rw.write(Event::Start(child))?;
                        through(rw, 1, true)?;
                    }
                }
                Event::Empty(child) => {
                    refuse_alternate_content(rw, list, &child)?;
                    if !self.leaves_out(rw, is_item, &child, &mut position) {
                        rw.write(Event::Empty(child))?;
                    }
                }
                Event::End(end) => {
                    self.write_added(rw.output_mut(), added)?;
                    rw.write(Event::End(end))?;
                    return Ok(());
                }
                other => rw.write(other)?,
            }
        }
        // A list with no end tag.
        self.write_added(rw.output_mut(), added)?;
        write_end(rw, &name_of(&start))
    }
}
