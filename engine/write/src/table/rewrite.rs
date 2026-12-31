//! [`TableEdit`]: the part of a table the workbook has, written again with
//! another range or its columns in another order.

mod columns;

use super::walk::{Misplaced, Place, TableChild, Walk};
use crate::sheet::{CellRange, retag};
use crate::{PartRewriter, WriteError, WriteLimits};
use columns::{content, moved};
use std::io::{BufRead, Write};
use xlsx_graft_diagnostics::{Diagnostic, Echo, SchemaReason};
use xlsx_graft_xml::XmlRewriter;
use xlsx_graft_xml::events::{BytesStart, Event};

/// What a [`TableEdit`] changes. Each of them removes the `insertRow` of the
/// root, which says that the table has no row but an empty one that Excel shows
/// for the first row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableChange {
    /// Nothing else.
    InsertRow,
    /// The table has the range given, and so has its `autoFilter`, which keeps
    /// its conditions and its sort.
    Range(CellRange),
    /// The table has the range given and other rows, so its `autoFilter` keeps
    /// no condition and no sort, and the `sortState` of the table is removed.
    Rows {
        /// The range, from the header row to the last row.
        range: CellRange,
        /// For each column from the left, the position from 0 that it had, each
        /// position once. A column is moved with its `id` and all it holds.
        columns: Vec<usize>,
    },
}

/// Writes the part of a table the workbook has with a [`TableChange`], every
/// other byte as it was. Give it to
/// [`PackageEdit::replace`](crate::PackageEdit::replace) for the
/// [`part`](crate::sheet::SheetTable::part) of a table, after
/// [`StructureEdit::apply`](crate::structure::StructureEdit::apply), which may
/// write the formulas of the same part again.
///
/// The range and the columns are not checked against the rows of the sheet: the
/// header cells hold the names of the columns. A `Range` and `Rows` are for a
/// [`resizable`](crate::sheet::SheetTable::resizable) table. For
/// another one whose elements are not where the schema has them, or for
/// `Rows` whose `columns` are not the positions of the columns the part has,
/// `finish` reports an `xml_schema_invalid` at the part and writes nothing.
#[derive(Debug)]
pub struct TableEdit {
    change: TableChange,
    limits: WriteLimits,
}

/// The reader and writer of the part.
type Rw<'a> = XmlRewriter<&'a mut dyn BufRead, &'a mut dyn Write>;

impl TableEdit {
    /// The writer of `change`, which reads the part under `limits`.
    #[must_use]
    pub fn new(change: TableChange, limits: WriteLimits) -> Self {
        Self { change, limits }
    }

    /// The range the change gives the table.
    fn range(&self) -> Option<CellRange> {
        match self.change {
            TableChange::InsertRow => None,
            TableChange::Range(range) | TableChange::Rows { range, .. } => Some(range),
        }
    }

    /// Writes the element `start`, which is at `place`, and, when the element
    /// is written another way than its start tag, the rest of it.
    fn element(
        &self,
        rw: &mut Rw<'_>,
        walk: &mut Walk,
        place: Place,
        (start, opened): (BytesStart<'static>, bool),
    ) -> Result<(), WriteError> {
        let range = || self.range().map(|range| ("ref", Some(range.to_string())));
        let start = match place {
            Place::Root => {
                let changes = [Some(("insertRow", None)), range()];
                retag(&start, &changes.into_iter().flatten().collect::<Vec<_>>())
            }
            Place::Child(TableChild::AutoFilter) => match range() {
                Some(range) => retag(&start, &[range]),
                None => start,
            },
            _ => start,
        };
        match (&self.change, place) {
            (TableChange::Rows { .. }, Place::Child(TableChild::AutoFilter)) => {
                skip(rw, walk, opened)?;
                Ok(rw.write(Event::Empty(start))?)
            }
            (TableChange::Rows { .. }, Place::Child(TableChild::SortState)) => {
                skip(rw, walk, opened)
            }
            (TableChange::Rows { columns, .. }, Place::Child(TableChild::Columns)) => {
                let at = rw.offset();
                let content = if opened {
                    content(rw, walk)?
                } else {
                    Vec::new()
                };
                let moved = moved(content, columns).ok_or_else(|| refused(at, "tableColumns"))?;
                put(rw, start, opened)?;
                let out = rw.output_mut();
                Ok(moved.iter().try_for_each(|text| out.write_all(text))?)
            }
            _ => put(rw, start, opened),
        }
    }
}

impl PartRewriter for TableEdit {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut rw: Rw<'_> = XmlRewriter::new(original, out, &self.limits.xml);
        let mut walk = Walk::default();
        let mut buf = Vec::new();
        while let Some(event) = rw.next(&mut buf)? {
            let (start, opened) = match event {
                Event::Start(start) => (start, true),
                Event::Empty(start) => (start, false),
                other => {
                    if matches!(other, Event::End(_)) {
                        walk.leave();
                    }
                    rw.write(other)?;
                    continue;
                }
            };
            let place = match walk.enter(&rw.resolve_element(start.name()), opened) {
                Ok(place) => place,
                // The root alone is written again, whatever it holds.
                Err(Misplaced) if self.change == TableChange::InsertRow => Place::Other,
                Err(Misplaced) => return Err(misplaced(&rw, &start)),
            };
            self.element(&mut rw, &mut walk, place, (start.into_owned(), opened))?;
        }
        Ok(())
    }
}

/// Writes `start` as a start tag when `opened`, else as an empty element.
fn put(rw: &mut Rw<'_>, start: BytesStart<'static>, opened: bool) -> Result<(), WriteError> {
    let event = if opened {
        Event::Start(start)
    } else {
        Event::Empty(start)
    };
    Ok(rw.write(event)?)
}

/// Reads the rest of the element that starts, to its end tag when it is
/// `opened`, and writes nothing of it.
fn skip(rw: &mut Rw<'_>, walk: &mut Walk, opened: bool) -> Result<(), WriteError> {
    let mut buf = Vec::new();
    let mut depth = usize::from(opened);
    while depth > 0
        && let Some(event) = rw.next(&mut buf)?
    {
        match event {
            Event::Start(_) => depth = depth.saturating_add(1),
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if opened {
        walk.leave();
    }
    Ok(())
}

/// The error that refuses the part for the element `start`, which starts at
/// the place the reader is at.
fn misplaced(rw: &Rw<'_>, start: &BytesStart<'_>) -> WriteError {
    let name = rw.resolve_element(start.name()).1;
    refused(rw.offset(), name.as_ref())
}

/// The error that refuses the part for the element `name` at `offset`:
/// `xml_schema_invalid`, `unexpected_element`.
fn refused(offset: u64, name: &str) -> WriteError {
    WriteError::Invalid(Diagnostic::XmlSchemaInvalid {
        offset,
        reason: SchemaReason::UnexpectedElement,
        name: Echo::new(name),
    })
}

#[cfg(test)]
mod properties;
#[cfg(test)]
mod tests;
