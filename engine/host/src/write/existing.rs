//! [`ExistingSheet`]: a worksheet the workbook had, which the `merge`,
//! `unmerge`, `columnWidth`, `rowHeight`, `freezePanes`, `protectSheet` and
//! `unprotectSheet` ops change.
//!
//! The sheet is opened as a [`SheetEdit`] when the first of these ops names
//! it, and each op but `merge` is applied to the `SheetEdit` when the op is
//! read: `unmerge` removes a range the part merges (or one an earlier `merge`
//! op gave), `columnWidth` and `rowHeight` set or remove a width or a height,
//! and `freezePanes`, `protectSheet` and `unprotectSheet` replace the panes
//! and the protection. The `merge` ops are held, each with the line of its op, and
//! given to the edit together when the session saves, so that the ranges are
//! checked in `O((n + k) log 16,384)` and not one at a time: a range that
//! overlaps a range the sheet holds is then `merge_overlap` (hint: that
//! range), and one that overlaps a table of the sheet `merge_table` (hint: the
//! table's `ref`), at the line of its op. A `cell` op, a `merge` op with
//! `clearValues` and a `rows` op write the cells of the sheet, which these
//! ops do not: they are refused (see [`refusal`]).
//!
//! The session counts what its sheets hold in [`Totals`], so that the limits
//! are on the session: the `merge` ops not yet saved, the runs of columns an
//! op gave a width (a `null` width is a run too), and the rows an op gave a
//! height (a `null` height too).

use super::added::too_many;
use super::column_runs::ColumnRuns;
use super::content_op::ContentOp;
use super::op_run::Run;
use super::stop::{Extra, Stop};
use super::totals::{MAX_COLUMN_RUNS, MAX_MERGES, MAX_ROW_HEIGHTS, Totals};
use std::collections::{BTreeSet, HashMap};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, MergeAllError, SheetEdit, SheetError};

/// A worksheet of the workbook that the session changes.
pub(super) struct ExistingSheet {
    edit: SheetEdit,
    /// The ranges to merge when the session saves, each with the line of the
    /// op that gave it, in the order given; one that an `unmerge` removed is
    /// `None`, so that the positions in `by_range` hold.
    merges: Vec<Option<(CellRange, u64)>>,
    /// The positions in `merges` of the ranges not removed, by their
    /// corners, so that `unmerge` does not look at every range.
    by_range: HashMap<CellRange, Vec<usize>>,
    /// How many ranges in `merges` are not removed.
    merge_count: usize,
    /// The columns an op gave a width, or no width, as runs: held to count
    /// them.
    widths: ColumnRuns<Option<f64>>,
    /// The rows an op gave a height, or no height: held to count them.
    heights: BTreeSet<u32>,
}

/// The place in the op and the reason an op is refused for a sheet the
/// workbook had before the session reads its part: `rows` writes only to a
/// sheet the session added, a sheet that is not a worksheet has no cells or
/// layout (`worksheet` is `false`), `cell` and `merge` with `clearValues` write
/// cells. `None` for an op that changes the layout.
pub(super) fn refusal(op: &ContentOp, worksheet: bool) -> Option<(&'static str, OpRefusal)> {
    match op {
        ContentOp::Rows(_) => Some(("/sheet", OpRefusal::RowsOnExistingSheet)),
        _ if !worksheet => Some(("/sheet", OpRefusal::NotWorksheet)),
        ContentOp::Cell(_) => Some(("/sheet", OpRefusal::SheetNotAdded)),
        ContentOp::Merge {
            clear_values: true, ..
        } => Some(("/clearValues", OpRefusal::SheetNotAdded)),
        _ => None,
    }
}

/// The `Stop` for an error of the engine that the ops were checked for.
fn engine<T>(result: Result<T, SheetError>) -> Result<T, Stop> {
    result.map_err(|error| Stop::io(error.to_string()))
}

impl ExistingSheet {
    /// The sheet whose part `edit` has read.
    pub(super) fn new(edit: SheetEdit) -> Self {
        Self {
            edit,
            merges: Vec::new(),
            by_range: HashMap::new(),
            merge_count: 0,
            widths: ColumnRuns::default(),
            heights: BTreeSet::new(),
        }
    }

    /// Applies the layout op `op` of `run`; an op `refusal` refuses is
    /// refused here too, for the case that `book/existing.rs` passes such an
    /// op, which it refuses before.
    ///
    /// # Errors
    ///
    /// The `Stop` of the op that a limit or the sheet refuses.
    pub(super) fn apply(
        &mut self,
        run: &Run<'_>,
        op: ContentOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        match op {
            ContentOp::Merge {
                range,
                clear_values: false,
            } => self.merge(run, range, totals),
            ContentOp::Unmerge(range) => self.unmerge(run, range, totals),
            ContentOp::ColumnWidth { first, last, width } => {
                self.column_width(run, (first, last, width), totals)
            }
            ContentOp::RowHeight { row, height } => self.row_height(run, row, height, totals),
            ContentOp::Freeze(panes) => self.freeze(panes),
            ContentOp::Protect(protection) => {
                self.edit.protect(protection);
                Ok(())
            }
            ContentOp::Unprotect => {
                self.edit.unprotect();
                Ok(())
            }
            refused => {
                let found = refusal(&refused, true);
                let (pointer, reason) = found.unwrap_or(("/sheet", OpRefusal::SheetNotAdded));
                Err(Stop::refused(run.line, run.op, pointer, reason, ""))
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
        if totals.merges >= MAX_MERGES {
            return Err(too_many(
                run,
                "/range",
                OpRefusal::MergesTooMany,
                MAX_MERGES,
            ));
        }
        self.by_range
            .entry(range)
            .or_default()
            .push(self.merges.len());
        self.merges.push(Some((range, run.line)));
        self.merge_count += 1;
        totals.merges += 1;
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
        let positions = self.by_range.remove(&range).unwrap_or_default();
        for position in &positions {
            self.merges
                .get_mut(*position)
                .into_iter()
                .for_each(|held| *held = None);
        }
        let removed = positions.len();
        self.merge_count -= removed;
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
        totals.column_runs = totals.column_runs + self.widths.len() - before;
        if totals.column_runs > MAX_COLUMN_RUNS {
            let reason = OpRefusal::ColumnWidthsTooMany;
            return Err(too_many(run, "/columns", reason, MAX_COLUMN_RUNS));
        }
        Ok(())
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
        if !self.heights.contains(&row) && totals.row_heights >= MAX_ROW_HEIGHTS {
            let reason = OpRefusal::RowHeightsTooMany;
            return Err(too_many(run, "/row", reason, MAX_ROW_HEIGHTS));
        }
        engine(self.edit.set_row_height(row, height))?;
        totals.row_heights += usize::from(self.heights.insert(row));
        Ok(())
    }

    /// Freezes `panes`, in place of the panes the sheet has.
    fn freeze(&mut self, panes: FrozenPanes) -> Result<(), Stop> {
        engine(self.edit.freeze_panes(panes.rows(), panes.columns()))
    }

    /// How many ranges are held to merge.
    pub(super) fn merge_count(&self) -> usize {
        self.merge_count
    }

    /// How many runs of columns an op gave a width.
    pub(super) fn column_run_count(&self) -> usize {
        self.widths.len()
    }

    /// How many rows an op gave a height.
    pub(super) fn row_height_count(&self) -> usize {
        self.heights.len()
    }

    /// The edit with the ranges held merged, when the session saves.
    ///
    /// # Errors
    ///
    /// `merge_overlap` or `merge_table` at the line of the op of the range
    /// the engine refuses, and `merges_too_many` when the ranges and the sheet's
    /// own are more than a sheet holds. The ranges are checked against the
    /// ranges the sheet holds now, after every `unmerge`, and the overlap
    /// reported is the first found from the top row of the sheet down, so its
    /// op is not always the first that overlaps.
    pub(super) fn finish(mut self) -> Result<SheetEdit, Stop> {
        let held: Vec<(CellRange, u64)> = self.merges.iter().flatten().copied().collect();
        let ranges: Vec<CellRange> = held.iter().map(|(range, _)| *range).collect();
        match self.edit.merge_all(&ranges) {
            Ok(()) => Ok(self.edit),
            Err(error) => Err(refusal_of(&held, error)),
        }
    }
}

/// The `Stop` for the error `error` of merging the ranges `held`, each with
/// the line of its op.
fn refusal_of(held: &[(CellRange, u64)], error: MergeAllError) -> Stop {
    let MergeAllError { index, error } = error;
    let line = held.get(index).map_or(0, |(_, line)| *line);
    let (reason, hint, max) = match &error {
        SheetError::MergeOverlap { other, .. } => {
            (OpRefusal::MergeOverlap, other.to_string(), None)
        }
        SheetError::MergeTable { table, .. } => (OpRefusal::MergeTable, table.to_string(), None),
        SheetError::TooManyMerges { limit, .. } => {
            let max = u64::try_from(*limit).ok();
            (OpRefusal::MergesTooMany, String::new(), max)
        }
        other => return Stop::io(other.to_string()),
    };
    let extra = Extra {
        max,
        ..Extra::default()
    };
    Stop::refused_with(line, "merge", "/range", reason, &hint, extra)
}

#[cfg(test)]
mod tests;
