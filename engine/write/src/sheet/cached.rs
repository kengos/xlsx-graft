//! [`CachedValues`]: a worksheet part without the cached value of its formula
//! cells, for a workbook that a reader must recalculate.
//!
//! A `c` element whose first child is an `f` (ECMA-376-1:2016 §18.3.1.40)
//! holds a formula, and its `v` child (§18.3.1.96) the value last calculated.
//! A formula the engine writes has no such value or a stale one, so the `v`
//! of each formula cell is removed, and with it the `t` attribute when it
//! says how a reader reads that `v` (`str`, `b`, `e`, `d`: ECMA-376-1:2016
//! §18.18.11 ST_CellType): a `t="str"` cell with no `v` is not a number cell,
//! and a reader that recalculates writes its own type. The other `t` values
//! (`n`, `s`, `inlineStr`) and every other attribute stay as they were: `n`
//! reads a `v` as a number, the same as no `t`; `s` reads a `v` as the index
//! into the shared string table, and `inlineStr` reads the children of `is`
//! and not the `v`, so neither says how the calculated value is read (Excel
//! writes the string a formula returns as `t="str"`). An empty `v` (`<v/>` or
//! `<v></v>`) of a formula cell is removed like any other, on purpose. The
//! start tag of a cell whose `t` is removed is written again with its other
//! attributes in order, double-quoted; every other tag is written byte for
//! byte.
//!
//! The schema orders the children of `c` as `f`, `v`, `is`, `extLst`
//! (§18.3.1.4), so the formula is the first child: a `c` whose first child
//! is not an `f` is no formula cell and is written as it came, and an `f`
//! after a `v` is not looked at. An `f` or a `v` is the element of the main
//! namespace, Transitional or Strict. A `c` is matched at any depth, so the
//! `v` of a cell inside `mc:AlternateContent` is removed like any other.
//!
//! The start tag of a `c` is held until its first child element is read, with
//! at most one text event of blanks after it. A comment, a processing
//! instruction, a CDATA section or text that is not blanks ends the holding:
//! the start tag is written as it came, then the held event, then that
//! event, and the rest of the `c` as it came (the `c` is not taken for a
//! formula cell). A second text event of blanks ends the holding the same
//! way; that condition only keeps the held blanks from being overwritten and
//! is not met in practice, since the XML reader returns a character
//! reference such as `&#32;` as an event of its own, not as text. So what is
//! held is at most the start tag and one event, which the XML limits bound.
//!
//! The first cell of the range of an array formula or a dynamic array formula
//! (both an `f` with `t="array"` and a `ref`; the `c` of a dynamic array
//! formula also has a `cm` attribute) is a formula cell, so its `v` is
//! removed. The other cells of the range have no `f`, so they are not formula
//! cells, and their `v`, the value last calculated, stays; an application that
//! recalculates calculates those values again. `CachedValues` keeps the `v` of
//! the other cells of the range on purpose; removing those values is not part
//! of `CachedValues`.
//!
//! [`CachedValueFilter`] does this one event at a time, for a caller that
//! already reads the part event by event; [`CachedValues`] is the loop over
//! the events `XmlRewriter` reads, as a [`PartRewriter`].
//!
//! For a workbook whose targets name an application other than Excel
//! (`Targets::names_other_apps` of `xlsx-graft-compat`), the caller rewrites
//! every worksheet with `CachedValues` and calls
//! `StructureEdit::set_application`, so such an application recalculates the
//! workbook when it opens it.

mod cell;

use crate::{PartRewriter, WriteError, WriteLimits};
use cell::{Cell, held, outside, stripping};
use std::io::{BufRead, Write};
use xlsx_graft_xml::XmlRewriter;
use xlsx_graft_xml::events::Event;

/// Writes a worksheet part without the cached values of its formula cells.
#[derive(Debug, Clone, Copy)]
pub struct CachedValues {
    limits: WriteLimits,
}

impl CachedValues {
    /// A rewriter that reads the part under `limits`.
    #[must_use]
    pub fn new(limits: WriteLimits) -> Self {
        Self { limits }
    }
}

impl PartRewriter for CachedValues {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut rewriter = XmlRewriter::new(original, out, &self.limits.xml);
        let mut filter = CachedValueFilter::default();
        let mut buf = Vec::new();
        while let Some(event) = rewriter.next(&mut buf)? {
            filter.event(&mut rewriter, event)?;
        }
        Ok(())
    }
}

/// The events of a worksheet part, one at a time, written without the cached
/// values of the formula cells.
#[derive(Default)]
pub(crate) struct CachedValueFilter {
    cell: Cell,
}

impl CachedValueFilter {
    /// Writes to `rewriter` what is to be written of `event`, an event
    /// `rewriter` just read (it resolves the names): nothing for what is
    /// removed, and nothing yet for the start tag of a `c` (and a text event
    /// of blanks after it) until its first child element, or another event
    /// that is not an element, is read.
    ///
    /// # Errors
    ///
    /// The error of the writer.
    pub(crate) fn event<R: BufRead, W: Write>(
        &mut self,
        rewriter: &mut XmlRewriter<R, W>,
        event: Event<'_>,
    ) -> Result<(), WriteError> {
        self.cell = match std::mem::take(&mut self.cell) {
            Cell::Outside => outside(rewriter, event)?,
            Cell::Held { start, space } => held(rewriter, start, space, event)?,
            Cell::Stripping { depth, dropping } => stripping(rewriter, depth, dropping, event)?,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests;
