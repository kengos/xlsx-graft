//! The `dimension` of the part: widened to hold the cells written, or set to
//! the cells of the rows that replace the rows of the part.
//!
//! Widened, its `ref` becomes the smallest range that holds the range it has
//! and the cells, when that is wider than the range it has. A `ref` that does
//! not read as a range is left as it is. Set, its `ref` becomes the range of
//! the cells of the replacing rows whatever it was. A part with no
//! `dimension` gets none.

use super::SheetEdit;
use super::apply::Rw;
use super::pass::through;
use super::tag::{attribute, retag};
use crate::error::WriteError;
use crate::sheet::CellRange;
use crate::sheet::dimension::dimension_ref;
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::events::{BytesStart, Event};

/// How the `ref` of the `dimension` changes.
pub(super) enum Change {
    /// Widened to hold the range of the cells written (none when no cell is
    /// written).
    Widen(Option<CellRange>),
    /// Set to the top-left and bottom-right cell of the replacing rows' cells
    /// (`None` for no cell, which is `A1`).
    Set(Option<(CellRef, CellRef)>),
}

impl SheetEdit {
    /// How the `dimension` changes: set when the rows are replaced, widened
    /// otherwise.
    pub(super) fn dimension_change(&self) -> Change {
        match &self.replaced {
            Some(rows) => Change::Set(rows.cells()),
            None => Change::Widen(self.bounds()),
        }
    }
}

/// The `ref` the `dimension` `start` gets under `change`, `None` when it is
/// left as it is: a widened `ref` only when the range it has is narrower than
/// the cells written, and `None` for a `ref` that does not read as a range.
fn new_ref(start: &BytesStart<'_>, change: Change) -> Option<String> {
    let bounds = match change {
        Change::Set(cells) => return Some(dimension_ref(cells)),
        Change::Widen(bounds) => bounds,
    };
    let current = attribute(start, "ref").and_then(|text| CellRange::parse(text.trim()).ok());
    let wider = current
        .zip(bounds)
        .map(|(current, bounds)| current.union(bounds))
        .filter(|wider| Some(*wider) != current);
    wider.map(|range| dimension_ref(Some((range.first(), range.last()))))
}

/// Writes the `dimension` `start` (`opened`: it has an end tag) with its `ref`
/// changed as `change` says.
///
/// # Errors
///
/// The error of the reader or the writer.
pub(super) fn stream(
    rw: &mut Rw<'_>,
    change: Change,
    (start, opened): (BytesStart<'static>, bool),
) -> Result<(), WriteError> {
    let start = match new_ref(&start, change) {
        Some(reference) => retag(&start, &[("ref", Some(reference))]),
        None => start,
    };
    if opened {
        rw.write(Event::Start(start))?;
        through(rw, 1, true)
    } else {
        Ok(rw.write(Event::Empty(start))?)
    }
}
