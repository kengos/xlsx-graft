//! The check that a value to write, or a clear, is not for a cell a formula
//! owns: the cell of a shared formula that has the `ref`, a cell of an array
//! formula's `ref` other than its top-left one, and a cell of a data table's
//! `ref`. The check reads the start tag of each `f` of the cells it passes
//! (the formulas are not held: a part may have a formula in each of its
//! rows).
//!
//! The check assumes that the cell that holds a formula with a `ref` is the
//! top-left cell of that range. It reads a formula only in the rows up to the
//! last row that has a cell written or is the last row of a range cleared.
//! The limit applies when the cell that holds the formula is in a row below
//! the top-left cell of its range, and that row is after that last row. In
//! that case a value written for a cell of the range, or a clear of one, is
//! not refused. In such a part, the check allows a value for the top-left cell
//! of an array formula's range, though that cell does not hold the formula,
//! and refuses one for the cell that holds it.

use super::{CellOp, CellOps};
use crate::error::{FormulaRange, WriteError};
use crate::sheet::CellRange;
use crate::sheet::edit::apply::Rw;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::tag::attribute;
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::events::{BytesStart, Event};

/// The kind of the formula `f` is, `None` for one that owns no range.
fn kind(f: &BytesStart<'_>) -> Option<FormulaRange> {
    match attribute(f, "t")?.as_str() {
        "shared" => Some(FormulaRange::Shared),
        "array" => Some(FormulaRange::Array),
        "dataTable" => Some(FormulaRange::DataTable),
        _ => None,
    }
}

impl CellOps {
    /// The first cell, in row order, that has a value to write or is cleared
    /// and that the formula of `kind` in the cell `at` owns, with the
    /// formula's `range`.
    fn owned(&self, kind: FormulaRange, at: CellRef, range: CellRange) -> Option<CellRef> {
        if matches!(kind, FormulaRange::Shared) {
            return self.has_value(at).then_some(at);
        }
        let (first, last) = (range.first(), range.last());
        let rows = (first.row(), 0)..=(last.row(), u16::MAX);
        // The top-left cell of an array formula's range holds the formula.
        let skip = matches!(kind, FormulaRange::Array).then_some(first);
        let value = (self.ops.range(rows))
            .filter(|(_, op)| op.has_value())
            .filter(|((_, column), _)| (first.column()..=last.column()).contains(column))
            .filter_map(|(&(row, column), _)| CellRef::new(column, row))
            .find(|&cell| Some(cell) != skip);
        let cleared = self.cleared_in(range, skip);
        let found = [value, cleared].into_iter().flatten();
        found.min_by_key(|cell| (cell.row(), cell.column()))
    }

    /// Whether the table has a value to write for the cell `at`, or a range
    /// cleared clears it.
    fn has_value(&self, at: CellRef) -> bool {
        let op = self.ops.get(&(at.row(), at.column()));
        op.is_some_and(CellOp::has_value) || self.clears(at)
    }

    /// Refuses the formula `f` of the cell `at` when it owns a cell that has a
    /// value to write. A formula that has no `ref` that reads as a range (a
    /// shared formula that is not the first, or a `ref` that is damaged)
    /// owns nothing known.
    fn check(&self, at: CellRef, f: &BytesStart<'_>) -> Result<(), WriteError> {
        let range = attribute(f, "ref").and_then(|text| CellRange::parse(text.trim()).ok());
        let (Some(formula), Some(range)) = (kind(f), range) else {
            return Ok(());
        };
        match self.owned(formula, at, range) {
            Some(cell) => Err(WriteError::CellInFormula {
                part: self.part.clone(),
                cell,
                range,
                formula,
            }),
            None => Ok(()),
        }
    }

    /// Reads the children of the `c` of the cell `at` (`opened`: it has
    /// children and an end tag), up to its end tag, writing them when `keep`,
    /// and checks each `f` among them.
    ///
    /// # Errors
    ///
    /// The error of the reader or the writer, and [`WriteError::CellInFormula`].
    pub(super) fn children(
        &self,
        rw: &mut Rw<'_>,
        at: CellRef,
        opened: bool,
        keep: bool,
    ) -> Result<(), WriteError> {
        let mut depth = usize::from(opened);
        let mut buf = Vec::new();
        while depth > 0
            && let Some(event) = rw.next(&mut buf)?
        {
            if depth == 1
                && let Event::Start(f) | Event::Empty(f) = &event
                && is_main(&rw.resolve_element(f.name()), "f")
            {
                self.check(at, f)?;
            }
            depth = match &event {
                Event::Start(_) => depth.saturating_add(1),
                Event::End(_) => depth.saturating_sub(1),
                _ => depth,
            };
            if keep {
                rw.write(event)?;
            }
        }
        Ok(())
    }
}
