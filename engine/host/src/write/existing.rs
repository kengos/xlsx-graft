//! [`ExistingSheet`]: a worksheet the workbook had, which the `cell`, `merge`,
//! `unmerge`, `columnWidth`, `rowHeight`, `freezePanes`, `protectSheet` and
//! `unprotectSheet` ops change.
//!
//! The sheet is opened as a [`SheetEdit`] when the first of these ops names
//! it, and each op but `merge` is applied to the `SheetEdit` when the op is
//! read: `unmerge` removes the merged range `range`, a range the part merges
//! (or one an earlier `merge` op gave), `columnWidth` and `rowHeight` set or
//! remove a width or a height (the `height` of a `row` is in points, 0 to 409,
//! or `null` for none), `freezePanes` and `protectSheet` replace the panes and
//! the protection, and `unprotectSheet` removes the protection. The `merge`
//! ops are held, each with the line of its op, and given to the edit together
//! when the session saves, so that the ranges are checked in
//! `O((n + k) log 16,384)` and not one at a time: a range that overlaps a
//! range the sheet holds is then `merge_overlap` (hint: that range), and one
//! that overlaps a table of the sheet `merge_table` (hint: the table's `ref`),
//! at the line of its op. A `cell` op writes a cell's value and format as
//! `cells.rs` says, and the cell formats it lays over the part's are held in
//! `formats.rs` until the session saves. A `merge` op with `clearValues` and a
//! `rows` op write the cells of the sheet in ways the layout ops and `cell` do
//! not: they are refused (see [`accepted`]).
//!
//! The session counts what its sheets hold in [`Totals`], so that the limits
//! are on the session: the `merge` ops not yet saved, the runs of columns an
//! op gave a width (a `null` width is a run too), and the rows an op gave a
//! height (a `null` height too).

mod accepted;
mod cells;
mod formats;
mod merges;

use self::formats::PendingFormats;
use self::merges::HeldMerges;
use super::column_runs::ColumnRuns;
use super::op_run::Run;
use super::stop::Stop;
use super::styles::Styles;
use super::styles_part::Open;
use super::totals::{Held, Totals};
use crate::rows::Lookups;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use xlsx_graft_cell::{CellRef, DateSystem};
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::{Package, PartName};
use xlsx_graft_style::Style;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetEdit, SheetError};

pub(super) use accepted::{ExistingOp, accepted};
pub(super) use cells::overlay_of;

/// A worksheet of the workbook that the session changes.
pub(super) struct ExistingSheet {
    edit: SheetEdit,
    /// The worksheet part the edit is of.
    part: PartName,
    /// The date system the workbook counts the dates of its cells in.
    system: DateSystem,
    /// The cell formats the `cell` ops laid over the formats of the part, to
    /// resolve when the session saves.
    formats: PendingFormats,
    /// The line of the last `cell` op that wrote a value to each cell, for the
    /// refusal of a value for a cell a formula owns.
    lines: BTreeMap<CellRef, u64>,
    /// The ranges to merge when the session saves.
    merges: HeldMerges,
    /// The columns an op gave a width, or no width, as runs: held to count
    /// them.
    widths: ColumnRuns<Option<f64>>,
    /// The rows an op gave a height, or no height: held to count them.
    heights: BTreeSet<u32>,
}

/// The `Stop` for an error of the engine that the ops were checked for.
fn engine<T>(result: Result<T, SheetError>) -> Result<T, Stop> {
    result.map_err(|error| Stop::io(error.to_string()))
}

impl ExistingSheet {
    /// The sheet whose part `part` `edit` has read, in a workbook that counts
    /// dates in `system`.
    pub(super) fn new(edit: SheetEdit, part: PartName, system: DateSystem) -> Self {
        Self {
            edit,
            part,
            system,
            formats: PendingFormats::default(),
            lines: BTreeMap::new(),
            merges: HeldMerges::default(),
            widths: ColumnRuns::default(),
            heights: BTreeSet::new(),
        }
    }

    /// The [`ExistingSheet`] of the worksheet at the part `index` of
    /// `package`, in a workbook that counts dates in `system`.
    ///
    /// # Errors
    ///
    /// `Stop::Failed` when `package` has no part `index` or reading the part
    /// fails; `Stop::Closed` when `SheetEdit::open` pushed a diagnostic for
    /// the part (damaged, not well formed, its root not a `worksheet`, or a
    /// table part that cannot be read).
    pub(super) fn open<R: Read + Seek>(
        package: &mut Package<R>,
        index: usize,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
        system: DateSystem,
    ) -> Result<Self, Stop> {
        let part = package.parts().get(index).map(|part| part.name().clone());
        let missing = Stop::io(format!("the part {index} of the package is missing"));
        let part = part.ok_or(missing)?;
        let opened = SheetEdit::open(package, &part, limits, diagnostics);
        let opened = opened.map_err(Stop::from)?.ok_or(Stop::Closed)?;
        Ok(Self::new(opened, part, system))
    }

    /// Applies the op `op` of `run`. `reading` is what a `cell` op is read with
    /// (see [`cells`]): the lookups of the style names, and the style the op
    /// lays over its cell's format.
    ///
    /// # Errors
    ///
    /// The `Stop` of the op that a limit or the sheet refuses, and what
    /// `cells.rs` says for a `cell` op.
    pub(super) fn apply(
        &mut self,
        run: &mut Run<'_>,
        op: ExistingOp,
        reading: (&Lookups<'_>, Option<&Style>),
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        match op {
            ExistingOp::Cell(cell) => self.cell(run, cell, reading),
            ExistingOp::Merge(range) => self.merge(run, range, totals),
            ExistingOp::Unmerge(range) => self.unmerge(run, range, totals),
            ExistingOp::ColumnWidth { first, last, width } => {
                self.column_width(run, (first, last, width), totals)
            }
            ExistingOp::RowHeight { row, height } => self.row_height(run, row, height, totals),
            ExistingOp::Freeze(panes) => self.freeze(panes),
            ExistingOp::Protect(protection) => {
                self.edit.protect(protection);
                Ok(())
            }
            ExistingOp::Unprotect => {
                self.edit.unprotect();
                Ok(())
            }
        }
    }

    /// Holds the range `range` of the op on line `run.line` to merge when the
    /// session saves. `totals` counts the ranges the session holds in all.
    ///
    /// # Errors
    ///
    /// `merges_too_many` when the session holds the most ranges already.
    fn merge(&mut self, run: &Run<'_>, range: CellRange, totals: &mut Totals) -> Result<(), Stop> {
        totals.add_merge(run)?;
        self.merges.hold(range, run.line);
        Ok(())
    }

    /// Removes every range with the corners of `range`: the sheet's own and
    /// the ones held to merge.
    ///
    /// # Errors
    ///
    /// `merge_missing` when the sheet merges no such range.
    fn unmerge(
        &mut self,
        run: &Run<'_>,
        range: CellRange,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let removed = self.merges.release(range);
        let in_part = self.edit.unmerge(range).is_ok();
        if removed == 0 && !in_part {
            let reason = OpRefusal::MergeMissing;
            return Err(Stop::refused(run.line, run.op, "/range", reason, ""));
        }
        totals.merges -= removed;
        Ok(())
    }

    /// Gives the columns `first` to `last` the width `width`, or none when
    /// it is `None`. `totals` counts the runs of columns that an op gave a
    /// width in all the session's sheets; the width is set on the `SheetEdit`
    /// before the count is checked, and a refusal ends the session, so the
    /// edit is not saved.
    ///
    /// # Errors
    ///
    /// `column_widths_too_many` when the session holds more than the most
    /// runs once the op is applied.
    fn column_width(
        &mut self,
        run: &Run<'_>,
        (first, last, width): (u16, u16, Option<f64>),
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        engine(self.edit.set_column_width(first, last, width))?;
        let before = self.widths.len();
        self.widths.set(first, last, width);
        totals.count_column_runs(before, self.widths.len(), run)
    }

    /// Gives the row `row` the height `height`, or none when it is `None`.
    /// `totals` counts the rows an op gave a height in all the session's
    /// sheets; a row that an op gave a height already is counted once.
    ///
    /// # Errors
    ///
    /// `row_heights_too_many` for a row not counted yet when the session
    /// holds the most rows already.
    fn row_height(
        &mut self,
        run: &Run<'_>,
        row: u32,
        height: Option<f64>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.row_height_refusal(!self.heights.contains(&row), run)?;
        engine(self.edit.set_row_height(row, height))?;
        totals.row_heights += usize::from(self.heights.insert(row));
        Ok(())
    }

    /// Freezes `panes`, in place of the panes the sheet has.
    fn freeze(&mut self, panes: FrozenPanes) -> Result<(), Stop> {
        engine(self.edit.freeze_panes(panes.rows(), panes.columns()))
    }

    /// What the sheet holds, for [`Totals::remove`] when the session deletes
    /// it.
    pub(super) fn held(&self) -> Held {
        Held {
            merges: self.merges.count(),
            column_runs: self.widths.len(),
            sheets_with_rows: 0,
            row_heights: self.heights.len(),
        }
    }

    /// The edit with the cell formats resolved and the ranges held merged,
    /// when the session saves: the part, and the line of the last op that
    /// wrote a value to each cell, come with it.
    ///
    /// # Errors
    ///
    /// See [`PendingFormats::resolve`] and [`HeldMerges::merge_into`].
    pub(super) fn finish<R: Read + Seek>(
        self,
        styles: &mut Styles,
        open: &mut Open<'_, R>,
    ) -> Result<Finished, Stop> {
        let mut edit = self.edit;
        self.formats.resolve(&mut edit, styles, open)?;
        let edit = self.merges.merge_into(edit)?;
        Ok(Finished {
            edit,
            part: self.part,
            lines: self.lines,
        })
    }
}

/// An [`ExistingSheet`] when the session saves it.
pub(super) struct Finished {
    pub(super) edit: SheetEdit,
    /// The worksheet part of the edit.
    pub(super) part: PartName,
    /// The line of the last op that wrote a value to each cell.
    pub(super) lines: BTreeMap<CellRef, u64>,
}

#[cfg(test)]
mod tests;
