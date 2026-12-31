//! [`TableRewriter`]: the [`PartRewriter`] of a table part. The part, which was
//! read whole when the sheet was opened, is written to memory first, because the
//! `tableColumn`s are put in their order once the last of them is read.

use super::super::child::TableChild;
use super::TableChange;
use crate::sheet::{CellRange, attribute, is_main, retag, through};
use crate::{PartRewriter, WriteError};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::ops::Range;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlLimits, XmlRewriter};

type Rw<'a> = XmlRewriter<&'a mut dyn BufRead, Vec<u8>>;

/// The start tag of an element, and whether it has an end tag.
type Opened = (BytesStart<'static>, bool);

/// Writes a table part with a [`TableChange`] made.
pub(super) struct TableRewriter {
    change: TableChange,
    limits: XmlLimits,
}

impl TableRewriter {
    /// The rewriter that makes `change`, reading the part under `limits`.
    pub(super) fn new(change: TableChange, limits: XmlLimits) -> Self {
        Self { change, limits }
    }

    /// The root `start` with its attributes changed.
    fn root(&self, start: &BytesStart<'_>) -> BytesStart<'static> {
        let mut changes = vec![("insertRow", None)];
        match &self.change {
            TableChange::Extend { range } | TableChange::Replace { range, .. } => {
                changes.push(("ref", Some(range.to_string())));
            }
            TableChange::FillInsertRow => {}
        }
        retag(start, &changes)
    }

    /// Writes the child `child` of the root.
    fn child(&self, rw: &mut Rw<'_>, child: Opened) -> Result<(), WriteError> {
        let kind = TableChild::of(&rw.resolve_element(child.0.name()));
        match (&self.change, kind) {
            (TableChange::Extend { range }, Some(TableChild::AutoFilter)) => {
                let start = retag(&child.0, &[("ref", Some(range.to_string()))]);
                copy(rw, (start, child.1))
            }
            (TableChange::Replace { range, order }, Some(TableChild::AutoFilter)) => {
                filter(rw, *range, order, child)
            }
            (TableChange::Replace { .. }, Some(TableChild::SortState)) => {
                through(rw, usize::from(child.1), false)
            }
            (TableChange::Replace { order, .. }, Some(TableChild::TableColumns)) => {
                columns(rw, order, child)
            }
            _ => copy(rw, child),
        }
    }
}

impl PartRewriter for TableRewriter {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut rw = XmlRewriter::new(original, Vec::new(), &self.limits);
        let mut buf = Vec::new();
        let mut at_root = true;
        while let Some(event) = rw.next(&mut buf)? {
            match event {
                Event::Start(start) if at_root => {
                    at_root = false;
                    rw.write(Event::Start(self.root(&start)))?;
                }
                Event::Empty(start) if at_root => rw.write(Event::Empty(self.root(&start)))?,
                Event::Start(start) => self.child(&mut rw, (start.into_owned(), true))?,
                Event::Empty(start) => self.child(&mut rw, (start.into_owned(), false))?,
                other => rw.write(other)?,
            }
        }
        Ok(out.write_all(&rw.into_inner())?)
    }
}

/// Writes the element `start` and the rest of it as they are.
fn copy(rw: &mut Rw<'_>, (start, opened): Opened) -> Result<(), WriteError> {
    if !opened {
        return Ok(rw.write(Event::Empty(start))?);
    }
    rw.write(Event::Start(start))?;
    through(rw, 1, true)
}

/// Writes the `autoFilter` `start` over `range`, with the buttons its
/// `filterColumn`s set and none of its conditions. `order` is that of
/// [`TableChange::Replace`]: a `filterColumn` moves with its column.
fn filter(
    rw: &mut Rw<'_>,
    range: CellRange,
    order: &[usize],
    (start, opened): Opened,
) -> Result<(), WriteError> {
    let positions: BTreeMap<usize, usize> = (order.iter().copied()).zip(0..).collect();
    let mut buttons = BTreeMap::new();
    let mut keep = |rw: &Rw<'_>, child: &BytesStart<'_>| {
        let mut keys = ["hiddenButton", "showButton"].iter();
        let sets = keys.any(|key| attribute(child, key).is_some());
        let column = attribute(child, "colId").and_then(|text| text.trim().parse().ok());
        let position = column.and_then(|column: usize| positions.get(&column));
        if let Some(position) = position.filter(|_| sets)
            && is_main(&rw.resolve_element(child.name()), "filterColumn")
        {
            let child = retag(child, &[("colId", Some(position.to_string()))]);
            buttons.entry(*position).or_insert(child);
        }
    };
    let mut buf = Vec::new();
    while opened && let Some(event) = rw.next(&mut buf)? {
        match event {
            Event::Start(child) => {
                keep(rw, &child);
                through(rw, 1, false)?;
            }
            Event::Empty(child) => keep(rw, &child),
            Event::End(_) => break,
            _ => {}
        }
    }
    let start = retag(&start, &[("ref", Some(range.to_string()))]);
    if buttons.is_empty() {
        return Ok(rw.write(Event::Empty(start))?);
    }
    let end = start.to_end().into_owned();
    rw.write(Event::Start(start))?;
    for button in buttons.into_values() {
        rw.write(Event::Empty(button))?;
    }
    Ok(rw.write(Event::End(end))?)
}

/// Writes the `tableColumns` `start` with its `tableColumn`s in the order
/// `order`, that of [`TableChange::Replace`], each as it was. What is between two
/// of them stays in its place.
fn columns(rw: &mut Rw<'_>, order: &[usize], (start, opened): Opened) -> Result<(), WriteError> {
    let start = retag(&start, &[("count", Some(order.len().to_string()))]);
    if !opened {
        return copy(rw, (start, opened));
    }
    rw.write(Event::Start(start))?;
    let mut spans = Vec::new();
    let mut buf = Vec::new();
    while let Some(event) = rw.next(&mut buf)? {
        let from = rw.output_mut().len();
        let child = match event {
            Event::Start(child) => (child.into_owned(), true),
            Event::Empty(child) => (child.into_owned(), false),
            Event::End(end) => {
                rw.write(Event::End(end))?;
                break;
            }
            other => {
                rw.write(other)?;
                continue;
            }
        };
        let is_column = is_main(&rw.resolve_element(child.0.name()), "tableColumn");
        copy(rw, child)?;
        spans.extend(is_column.then(|| from..rw.output_mut().len()));
    }
    reorder(rw.output_mut(), &spans, order);
    Ok(())
}

/// Puts the bytes of `out` at `spans`, which follow one another, in the order
/// `order`: the place of the span `n` gets what the span `order[n]` held.
fn reorder(out: &mut Vec<u8>, spans: &[Range<usize>], order: &[usize]) {
    let Some(start) = spans.first().map(|span| span.start) else {
        return;
    };
    let written = out.split_off(start);
    let end = start + written.len();
    let at = |from: usize, to: usize| written.get(from - start..to - start).unwrap_or_default();
    let nexts = (spans.iter().skip(1).map(|span| span.start)).chain([end]);
    for ((span, next), position) in spans.iter().zip(nexts).zip(order) {
        let from = spans.get(*position).unwrap_or(span);
        out.extend_from_slice(at(from.start, from.end));
        out.extend_from_slice(at(span.end, next));
    }
}
