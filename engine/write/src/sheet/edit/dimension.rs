//! Widens the `dimension` of the part to hold the cells written: its `ref`
//! becomes the smallest range that holds the range it has and the cells, when
//! that is wider than the range it has. A `ref` that does not read as a range
//! is left as it is, and a part with no `dimension` gets none.

use super::apply::Rw;
use super::pass::through;
use super::tag::{attribute, retag};
use crate::error::WriteError;
use crate::sheet::CellRange;
use crate::sheet::dimension::dimension_ref;
use xlsx_graft_xml::events::{BytesStart, Event};

/// Writes the `dimension` `start` (`opened`: it has an end tag) with its `ref`
/// widened to hold `bounds`, the range of the cells written (none when no
/// cell is written).
///
/// # Errors
///
/// The error of the reader or the writer.
pub(super) fn stream(
    rw: &mut Rw<'_>,
    bounds: Option<CellRange>,
    (start, opened): (BytesStart<'static>, bool),
) -> Result<(), WriteError> {
    let current = attribute(&start, "ref").and_then(|text| CellRange::parse(text.trim()).ok());
    let wider = current
        .zip(bounds)
        .map(|(current, bounds)| current.union(bounds))
        .filter(|wider| Some(*wider) != current);
    let start = match wider {
        Some(range) => {
            let reference = dimension_ref(Some((range.first(), range.last())));
            retag(&start, &[("ref", Some(reference))])
        }
        None => start,
    };
    if opened {
        rw.write(Event::Start(start))?;
        through(rw, 1, true)
    } else {
        Ok(rw.write(Event::Empty(start))?)
    }
}
