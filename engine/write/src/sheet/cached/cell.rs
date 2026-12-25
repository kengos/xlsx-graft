//! The state of the filter of `CachedValues` in a `c` element: which events
//! it holds, writes or leaves out.

use super::place::Place;
use super::ranges::ArrayRanges;
use crate::WriteError;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::tag::{attribute, retag};
use std::io::{BufRead, Write};
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::XmlRewriter;
use xlsx_graft_xml::events::{BytesStart, Event};

/// Where the filter is in the part.
#[derive(Default)]
pub(super) enum Cell {
    /// Outside a `c` element, or inside one that is written as it came.
    #[default]
    Outside,
    /// In a `c` whose start tag is held until its first child element is
    /// seen. Besides the start tag, at most one text event of blanks is held
    /// (`space`): any other event that is not an element, or a second text
    /// event, ends the holding. `at` is the cell, when it is known.
    Held {
        start: BytesStart<'static>,
        at: Option<CellRef>,
        space: Option<Event<'static>>,
    },
    /// In a formula cell or a cell inside the range of an array formula,
    /// `depth` elements deep (the `c` is 1), not writing the `v` that was
    /// opened at depth `dropping`.
    Stripping {
        depth: usize,
        dropping: Option<usize>,
    },
}

/// Whether `start` is the element `local` of the main namespace.
fn named<R: BufRead, W: Write>(
    rewriter: &XmlRewriter<R, W>,
    start: &BytesStart<'_>,
    local: &str,
) -> bool {
    is_main(&rewriter.resolve_element(start.name()), local)
}

/// `event` outside a cell: a `c` start holds, anything else is written.
/// `place` reads the start tag of each `row` and `c`.
pub(super) fn outside<R: BufRead, W: Write>(
    rewriter: &mut XmlRewriter<R, W>,
    place: &mut Place,
    event: Event<'_>,
) -> Result<Cell, WriteError> {
    if let Event::Start(start) | Event::Empty(start) = &event {
        if named(rewriter, start, "row") {
            place.row(start);
        } else if named(rewriter, start, "c") {
            let at = place.cell(start);
            if let Event::Start(start) = event {
                return Ok(Cell::Held {
                    start: start.into_owned(),
                    at,
                    space: None,
                });
            }
        }
    }
    rewriter.write(event)?;
    Ok(Cell::Outside)
}

/// Why the `v` of a cell is a calculated value.
enum Calculated {
    /// The cell holds a formula.
    Formula,
    /// The cell is inside the range of an array formula another cell holds.
    InArray,
}

/// Why the `v` of the cell `at`, whose start tag is `start` and whose first
/// child is the element `child`, is a calculated value; `None` when it is not
/// taken for one. The range of an array formula is added to `ranges`.
fn calculated<R: BufRead, W: Write>(
    rewriter: &XmlRewriter<R, W>,
    ranges: &mut ArrayRanges,
    start: &BytesStart<'_>,
    at: Option<CellRef>,
    child: &BytesStart<'_>,
) -> Option<Calculated> {
    if named(rewriter, child, "f") {
        at.into_iter().for_each(|at| ranges.add(at, child));
        return Some(Calculated::Formula);
    }
    let inside = named(rewriter, child, "v")
        && at.is_some_and(|at| ranges.contains(at))
        && attribute(start, "t").as_deref() != Some("inlineStr");
    inside.then_some(Calculated::InArray)
}

/// `event` in the cell `at` with no child element read yet. An element decides
/// whether the `v` of the cell is removed. A text event of blanks is held when
/// none is, and any other event, the end of the `c` included, ends the holding:
/// the cell is written as it came, with the rest of it.
pub(super) fn held<R: BufRead, W: Write>(
    rewriter: &mut XmlRewriter<R, W>,
    ranges: &mut ArrayRanges,
    (start, at, space): (BytesStart<'static>, Option<CellRef>, Option<Event<'static>>),
    event: Event<'_>,
) -> Result<Cell, WriteError> {
    let calculated = match &event {
        Event::Start(child) | Event::Empty(child) => {
            calculated(rewriter, ranges, &start, at, child)
        }
        Event::Text(text) if space.is_none() && text.bytes().all(|b| b.is_ascii_whitespace()) => {
            return Ok(Cell::Held {
                start,
                at,
                space: Some(event.into_owned()),
            });
        }
        _ => None,
    };
    let start = match &calculated {
        Some(why) => untyped(start, why),
        None => start,
    };
    rewriter.write(Event::Start(start))?;
    space.map_or(Ok(()), |text| rewriter.write(text))?;
    if calculated.is_some() {
        return stripping(rewriter, 1, None, event);
    }
    rewriter.write(event)?;
    Ok(Cell::Outside)
}

/// `start` without its `t` when the `t` says how the removed `v` is read:
/// `str`, `b`, `e` and `d` (an ISO 8601 date, ECMA-376-1:2016 §18.18.11), and
/// `s` for a cell that holds no formula, which is left with nothing that
/// names a shared string.
fn untyped(start: BytesStart<'static>, why: &Calculated) -> BytesStart<'static> {
    match (attribute(&start, "t").as_deref(), why) {
        (Some("str" | "b" | "e" | "d"), _) | (Some("s"), Calculated::InArray) => {
            retag(&start, &[("t", None)])
        }
        _ => start,
    }
}

/// `event` in a cell whose `v` is removed, `depth` elements deep, not writing
/// the `v` opened at depth `dropping` when there is one.
pub(super) fn stripping<R: BufRead, W: Write>(
    rewriter: &mut XmlRewriter<R, W>,
    depth: usize,
    dropping: Option<usize>,
    event: Event<'_>,
) -> Result<Cell, WriteError> {
    let value =
        |child: &BytesStart<'_>| depth == 1 && dropping.is_none() && named(rewriter, child, "v");
    let (depth, dropping, write) = match &event {
        Event::Start(child) => {
            let deeper = depth.saturating_add(1);
            let opened = dropping.or(value(child).then_some(deeper));
            (deeper, opened, opened.is_none())
        }
        Event::Empty(child) => (depth, dropping, dropping.is_none() && !value(child)),
        Event::End(_) => (
            depth.saturating_sub(1),
            dropping.filter(|at| *at != depth),
            dropping.is_none(),
        ),
        _ => (depth, dropping, dropping.is_none()),
    };
    if write {
        rewriter.write(event)?;
    }
    Ok(if depth == 0 {
        Cell::Outside
    } else {
        Cell::Stripping { depth, dropping }
    })
}
