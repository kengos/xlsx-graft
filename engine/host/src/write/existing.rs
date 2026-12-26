//! [`ExistingSheet`]: a worksheet the workbook had, which the `cell`,
//! `appendRows`, `replaceRows`, `merge`, `unmerge`, `columnWidth`,
//! `rowHeight`, `freezePanes`, `protectSheet`, `unprotectSheet`,
//! `dataValidation`, `conditionalFormat`, `removeDataValidation` and
//! `removeConditionalFormat` ops change.
//!
//! The sheet is opened as a [`SheetEdit`] when the first of these ops names it,
//! and each op other than `appendRows`, `replaceRows` and a `merge` without
//! `clearValues` is applied to the `SheetEdit` when the op is read: `unmerge`
//! removes the merged range `range`, a range the part merges (or one an earlier
//! `merge` op gave), `columnWidth` and `rowHeight` set or remove a width or a
//! height (the `height` of a `row` is in points, 0 to 409, or `null` for none),
//! `freezePanes` and `protectSheet` replace the panes and the protection, and
//! `unprotectSheet` removes the protection. The `merge` ops without
//! `clearValues` are held, each with the line of its op, and given to the edit
//! together when the session saves, so that the ranges are checked in
//! `O((n + k) log 16,384)` and not one at a time: a range that overlaps a
//! range the sheet holds is then `merge_overlap` (hint: that range), and one
//! that overlaps a table of the sheet `merge_table` (hint: the table's `ref`),
//! at the line of its op. A `cell` op writes a cell's value and format as
//! `cells.rs` says, and the cell formats it lays over the part's are held in
//! `formats.rs` until the session saves. A `merge` op with `clearValues` merges
//! its range and clears the values of the range's cells other than its top-left
//! one when the op is applied (`merges.rs`). The `appendRows` and `replaceRows`
//! ops write rows (`rows.rs`); a `rows` op is refused (see [`accepted`]). A
//! `dataValidation` op adds a rule to the `SheetEdit`, and a
//! `removeDataValidation` op removes the rules inside its range
//! (`validations.rs`). The rules of the `conditionalFormat` ops are held, and
//! the worksheet saved does not hold them yet; `removeConditionalFormat`
//! removes none.
//!
//! The session counts what its sheets hold in [`Totals`], so that the limits
//! are on the session: the ranges of the `merge` ops (those without
//! `clearValues` not yet merged, and those with `clearValues`, merged when
//! the op is applied), the runs of columns an op gave a width (a `null` width
//! is a run too), the rows an op gave a height (a `null` height too), the
//! sheets the session writes rows to, and the data validations and the
//! conditional format rules the ops added.

mod accepted;
mod cells;
mod finished;
mod formats;
mod headers;
mod layout;
mod merges;
mod rows;
mod validations;

use self::formats::PendingFormats;
use self::merges::HeldMerges;
use self::rows::SheetRows;
use super::column_runs::ColumnRuns;
use super::op_run::Run;
use super::row_stream::Maker;
use super::rules::HeldFormats;
use super::stop::Stop;
use super::totals::{Held, Totals};
use crate::rows::Lookups;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use xlsx_graft_cell::{CellRef, DateSystem};
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::{Package, PartName};
use xlsx_graft_style::Style;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::{CellRange, SheetEdit, SheetError};

pub(super) use accepted::{ExistingOp, accepted};
pub(super) use cells::overlay_of;
pub(super) use finished::Finished;

/// A worksheet of the workbook that the session changes.
pub(super) struct ExistingSheet<'s> {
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
    /// What makes the writer of the rows of `appendRows` and `replaceRows`.
    maker: Maker<'s>,
    /// The rows `appendRows` and `replaceRows` ops wrote.
    rows: SheetRows<'s>,
    /// `true` when a `cell`, `rowHeight`, `appendRows` or `merge` op with
    /// `clearValues` changed the rows; `replaceRows` is then refused.
    edited: bool,
    /// The ranges the `merge` ops with `clearValues` cleared, each with the
    /// line of its op.
    clears: Vec<(CellRange, u64)>,
    /// How many data validations the ops added.
    validations_added: usize,
    /// The conditional format rules the ops gave.
    formats_held: HeldFormats,
}

/// The `Stop` for an error of the engine that the ops were checked for.
fn engine<T>(result: Result<T, SheetError>) -> Result<T, Stop> {
    result.map_err(|error| Stop::io(error.to_string()))
}

impl<'s> ExistingSheet<'s> {
    /// The sheet whose part `part` `edit` has read, in a workbook that counts
    /// dates in `system`; `maker` makes the writer of its rows.
    pub(super) fn new(
        edit: SheetEdit,
        part: PartName,
        system: DateSystem,
        maker: Maker<'s>,
    ) -> Self {
        Self {
            edit,
            part,
            system,
            formats: PendingFormats::default(),
            lines: BTreeMap::new(),
            merges: HeldMerges::default(),
            widths: ColumnRuns::default(),
            heights: BTreeSet::new(),
            maker,
            rows: SheetRows::new(),
            edited: false,
            clears: Vec::new(),
            validations_added: 0,
            formats_held: HeldFormats::default(),
        }
    }

    /// The [`ExistingSheet`] of the worksheet at the part `index` of
    /// `package`, in a workbook that counts dates in `system`; `maker` makes
    /// the writer of its rows.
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
        (system, maker): (DateSystem, Maker<'s>),
    ) -> Result<Self, Stop> {
        let part = package.parts().get(index).map(|part| part.name().clone());
        let missing = Stop::io(format!("the part {index} of the package is missing"));
        let part = part.ok_or(missing)?;
        // The only bytes a `SheetEdit` spills at `part_spill_bytes` are those
        // of its rules.
        let limits = WriteLimits {
            part_spill_bytes: maker.rule_spill_at(),
            ..*limits
        };
        let opened = SheetEdit::open(package, &part, &limits, diagnostics);
        let opened = opened.map_err(Stop::from)?.ok_or(Stop::Closed)?;
        Ok(Self::new(opened, part, system, maker))
    }

    /// Applies the op `op` of `run`. `reading` is what a `cell` op is read with
    /// (see [`cells`]): the lookups of the style names, and the style the op
    /// lays over its cell's format. `name` gives the name of the sheet as the
    /// workbook spells it, which a `dataValidation` op needs.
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
        name: &dyn Fn() -> String,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        match op {
            ExistingOp::Cell(cell) => self.cell(run, cell, reading),
            ExistingOp::AppendRows(line) => self.append_rows(run, &line, reading.0, totals),
            ExistingOp::ReplaceRows(line) => self.replace_rows(run, &line, reading.0, totals),
            ExistingOp::Merge(range) => self.merge(run, range, totals),
            ExistingOp::ClearMerge(range) => self.clear_merge(run, range, totals),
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
            ExistingOp::DataValidation(rule) => self.add_validation(run, &rule, &name(), totals),
            ExistingOp::ConditionalFormat(rule) => self.formats_held.add(run, rule, totals),
            ExistingOp::RemoveDataValidation(range) => self.remove_validations(run, range),
            ExistingOp::RemoveConditionalFormat(range) => {
                self.formats_held.remove(range);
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

    /// What the sheet holds, for [`Totals::remove`] when the session deletes
    /// it.
    pub(super) fn held(&self) -> Held {
        Held {
            merges: self.merges.count(),
            column_runs: self.widths.len(),
            sheets_with_rows: self.rows.held(),
            row_heights: self.heights.len(),
            validations: self.validations_added,
            conditional_formats: self.formats_held.count(),
        }
    }
}

#[cfg(test)]
mod tests;
