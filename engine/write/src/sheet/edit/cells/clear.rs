//! The merged ranges whose values `SheetEdit::clear_merged_values` clears:
//! the ranges are held as their corners, so a call costs the same for a
//! range of one million cells as for one of four, and `cells/stream.rs` asks
//! for each cell it reads whether a range clears it.

use super::{CellOp, CellOps};
use crate::sheet::edit::SheetEdit;
use crate::sheet::{CellRange, SheetError};
use xlsx_graft_cell::CellRef;

impl CellOps {
    /// Clears the cells of `range` other than its top-left cell, as
    /// `SheetEdit::clear_merged_values` says. A cell the table has a value
    /// or a format for is written without the value, with the format it
    /// would have had; a call for the cell after this one overrides it.
    pub(super) fn clear(&mut self, range: CellRange) {
        let (first, last) = (range.first(), range.last());
        let rows = (first.row(), 0)..=(last.row(), u16::MAX);
        let top_left = (first.row(), first.column());
        let columns = first.column()..=last.column();
        for (key, op) in self.ops.range_mut(rows) {
            if *key != top_left && columns.contains(&key.1) {
                *op = CellOp::Blank(op.style());
            }
        }
        if !self.cleared.contains(&range) {
            self.cleared.push(range);
        }
        self.cleared_row = self.cleared_row.max(last.row());
    }

    /// Whether a range cleared holds `at` and does not have it as its
    /// top-left cell.
    pub(super) fn clears(&self, at: CellRef) -> bool {
        (self.cleared.iter()).any(|range| range.first() != at && range.contains(at))
    }

    /// The first cell, in row order, that a range cleared clears and that is
    /// in `range` (the `ref` of a formula) and is not `skip`: `None` when
    /// there is none.
    pub(super) fn cleared_in(&self, range: CellRange, skip: Option<CellRef>) -> Option<CellRef> {
        let cells = self
            .cleared
            .iter()
            .filter(|cleared| cleared.overlaps(range));
        let firsts = cells.filter_map(|&cleared| first_in(cleared, range, skip));
        firsts.min_by_key(|cell| (cell.row(), cell.column()))
    }
}

/// The first cell, in row order, of the cells that `cleared` and `range`
/// share, other than the top-left cell of `cleared` and `skip`. `cleared`
/// and `range` share a cell.
fn first_in(cleared: CellRange, range: CellRange, skip: Option<CellRef>) -> Option<CellRef> {
    let (a, b) = (cleared.first(), cleared.last());
    let (c, d) = (range.first(), range.last());
    let rows = a.row().max(c.row())..=b.row().min(d.row());
    let columns = a.column().max(c.column())..=b.column().min(d.column());
    let cells = rows.flat_map(|row| {
        columns
            .clone()
            .filter_map(move |column| CellRef::new(column, row))
    });
    // At most the two cells that are left out come before the one found.
    let mut cells = cells.filter(|&cell| cell != a && Some(cell) != skip);
    cells.next()
}

impl SheetEdit {
    /// Clears the cells of `range` other than its top-left one, in a range
    /// the sheet merges now: `apply` writes each such cell the part has as
    /// `<c r="B2" s="n"/>`, with the `s` it had and no value, formula, `t`,
    /// `cm`, `vm` or `ph` (a merged range shows its top-left cell only, and
    /// Excel keeps the values of the others, hidden). The top-left cell is
    /// not touched, and no cell or row the part lacks is written for the
    /// clear (a cell the part lacks that an earlier
    /// [`set_cell`](Self::set_cell) or
    /// [`set_cell_style`](Self::set_cell_style) wrote is written as a `<c>`
    /// with no value). A cell the sheet's calls wrote before gets the value cleared
    /// and keeps the format it had; a [`set_cell`](Self::set_cell) after the
    /// clear writes its value, and a
    /// [`set_cell_style`](Self::set_cell_style) after it writes the format
    /// and no value (also for a cell the part lacks).
    ///
    /// Whether `range` is merged is checked when this is called: a later
    /// [`unmerge`](Self::unmerge) of the range does not undo the clear, so
    /// the values stay cleared in cells that are no longer merged. A caller
    /// that wants those values to stay calls `unmerge` first, after which
    /// this refuses the range. A range is held as its corners, so the memory
    /// of a `SheetEdit` grows with the number of calls and not with the size
    /// of the ranges; `apply` compares each cell it reads in the rows up to
    /// the last row of the ranges with every range, so its time grows with
    /// the number of cells read times the number of ranges.
    ///
    /// The cells are cleared by `apply`, which refuses (with
    /// [`WriteError::CellInFormula`](crate::WriteError::CellInFormula)) a
    /// cell that a formula of the part owns, as it does for
    /// [`set_cell`](Self::set_cell).
    ///
    /// When this call clears a cell of a table's header row, the cell holds
    /// no string, not the `name` of the table's `tableColumn`, and Excel 16.115
    /// repairs the table when it opens the workbook. `SheetEdit` reads the
    /// `ref` and the `headerRowCount` of each table
    /// ([`table_headers`](Self::table_headers)) but not the `name` of its
    /// `tableColumn`s, so it does not refuse such a cell; the caller reads
    /// `table_headers` and does not call `clear_merged_values` for a range
    /// holding such a cell.
    ///
    /// The last row of `range` counts in [`last_row`](Self::last_row).
    ///
    /// # Errors
    ///
    /// [`SheetError::RowsReplaced`] after
    /// [`replace_rows`](Self::replace_rows), before the arguments are checked;
    /// [`SheetError::RowInAppended`] when the last row of `range` is in the
    /// rows [`append_rows`](Self::append_rows) took;
    /// [`SheetError::MergeMissing`] when the sheet does not merge a range
    /// with the corners of `range` now (a range of the part that `unmerge`
    /// removed, one that `merge` added and `unmerge` removed, or none).
    /// Nothing changes.
    pub fn clear_merged_values(&mut self, range: CellRange) -> Result<(), SheetError> {
        self.check_not_replaced()?;
        self.check_row(range.last().row())?;
        if !self.merges.holds(range) {
            return Err(SheetError::MergeMissing { range });
        }
        self.cells.clear(range);
        Ok(())
    }
}
