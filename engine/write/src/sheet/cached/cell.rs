//! The state of the filter of `CachedValues` in a `c` element: which events
//! it holds, writes or leaves out.

use crate::WriteError;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::tag::{attribute, retag};
use std::io::{BufRead, Write};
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
    /// event, ends the holding.
    Held {
        start: BytesStart<'static>,
        space: Option<Event<'static>>,
    },
    /// In a formula cell, `depth` elements deep (the `c` is 1), not writing the
    /// `v` that was opened at depth `dropping`.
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
pub(super) fn outside<R: BufRead, W: Write>(
    rewriter: &mut XmlRewriter<R, W>,
    event: Event<'_>,
) -> Result<Cell, WriteError> {
    match event {
        Event::Start(start) if named(rewriter, &start, "c") => Ok(Cell::Held {
            start: start.into_owned(),
            space: None,
        }),
        other => {
            rewriter.write(other)?;
            Ok(Cell::Outside)
        }
    }
}

/// `event` in a cell with no child element read yet. An element decides
/// whether it is a formula cell. A text event of blanks is held when none is,
/// and any other event, the end of the `c` included, ends the holding: the
/// cell is not taken for a formula cell, and is written as it came, with the
/// rest of it.
pub(super) fn held<R: BufRead, W: Write>(
    rewriter: &mut XmlRewriter<R, W>,
    start: BytesStart<'static>,
    space: Option<Event<'static>>,
    event: Event<'_>,
) -> Result<Cell, WriteError> {
    let (formula, opened) = match &event {
        Event::Start(child) => (named(rewriter, child, "f"), true),
        Event::Empty(child) => (named(rewriter, child, "f"), false),
        Event::Text(text) if space.is_none() && text.bytes().all(|b| b.is_ascii_whitespace()) => {
            return Ok(Cell::Held {
                start,
                space: Some(event.into_owned()),
            });
        }
        _ => {
            rewriter.write(Event::Start(start))?;
            space.map_or(Ok(()), |text| rewriter.write(text))?;
            rewriter.write(event)?;
            return Ok(Cell::Outside);
        }
    };
    let start = if formula { untyped(start) } else { start };
    rewriter.write(Event::Start(start))?;
    space.map_or(Ok(()), |text| rewriter.write(text))?;
    rewriter.write(event)?;
    Ok(if formula {
        Cell::Stripping {
            depth: usize::from(opened).saturating_add(1),
            dropping: None,
        }
    } else {
        Cell::Outside
    })
}

/// `start` of a formula cell without its `t` when the `t` says how the removed
/// `v` is read: `str`, `b`, `e` and `d` (an ISO 8601 date,
/// ECMA-376-1:2016 §18.18.11).
fn untyped(start: BytesStart<'static>) -> BytesStart<'static> {
    match attribute(&start, "t").as_deref() {
        Some("str" | "b" | "e" | "d") => retag(&start, &[("t", None)]),
        _ => start,
    }
}

/// `event` in a formula cell, `depth` elements deep, not writing the `v` opened
/// at depth `dropping` when there is one.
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
