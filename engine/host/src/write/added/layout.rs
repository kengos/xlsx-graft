//! [`Layout`]: what the ops of a sheet the session added say of its merged
//! cells, column widths, frozen panes, auto filter and protection, held until
//! the sheet is finished and written into its [`NewWorksheet`].
//!
//! - `merge` merges the `range` (`A1:B2`; one cell is `single_cell_range`).
//!   The sheets of a session hold at most 262,144 ranges in all (the most one
//!   sheet may hold in Excel), because the session keeps each range until it
//!   saves, and a sheet that is deleted is no longer counted; a range past
//!   that is `merges_too_many`. A range that overlaps another is found when the
//!   workbook is saved, as `merge_overlap` at the line of the later range of
//!   the first overlap the engine finds, which is not always the first op that
//!   overlaps: a fault of another op after it is reported first.
//! - `columnWidth` gives the `columns` (`B` or `B:D`) the `width`, from 0 to
//!   255; a later op replaces the width of a column. The session keeps the
//!   columns that have a width as runs, each a column or neighbouring columns
//!   that one op gave a width, and a later op shortens or removes the runs it
//!   overlaps. The sheets of a session hold at most 65,536 runs in all, and a
//!   sheet that is deleted is no longer counted; an op that leaves more is
//!   `column_widths_too_many`.
//! - `freezePanes` freezes the first `rows` rows and `columns` columns (each
//!   0 when left out; 0 and 0 freeze nothing); the panes of a later op replace
//!   those of an earlier one.
//! - `autoFilter` sets the `range` of the auto filter, from its header row to
//!   its last row, or removes the filter for `null`; the range of a later op
//!   replaces that of an earlier one. The defined name of the filter is set by
//!   the workbook (`book/content.rs`).
//! - A merged range and the range of the auto filter share no cell with a table
//!   of the sheet, whose range is known when the workbook is saved: they are
//!   then `merge_table` and `auto_filter_table`, at the lines of their ops.
//! - `protectSheet` protects the sheet, with the `password` (hashed with the
//!   `salt`, 16 bytes in base64 or, when left out, those of
//!   [`WriteRequest::salt`](crate::write::WriteRequest::salt), and the
//!   `spinCount`, 100000 when left out) and what `allow` says is allowed
//!   (fifteen booleans named as the dialog of Excel names them); the
//!   protection of a later op replaces that of an earlier one.

use super::super::column_runs::ColumnRuns;
use super::super::stop::Stop;
use super::super::tables::{PlacedTable, Taken, off_filters, off_merges};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{
    CellRange, ColumnWidth, Columns, FrozenPanes, MergedCells, NewWorksheet, SheetError,
    SheetProtection,
};

/// The merged ranges, widths, panes, auto filter and protection of a sheet
/// added.
#[derive(Default)]
pub(super) struct Layout {
    /// The ranges to merge, each with the line of the op that gave it.
    merges: Vec<(CellRange, u64)>,
    /// The columns that have a width, as runs. A later op's width replaces an
    /// earlier one's.
    widths: ColumnRuns<f64>,
    panes: Option<FrozenPanes>,
    /// The range of the auto filter, with the line of the op that gave it.
    auto_filter: Option<(CellRange, u64)>,
    protection: Option<SheetProtection>,
}

impl Layout {
    /// Adds the range `range`, given by the op on line `line`.
    pub(super) fn merge(&mut self, range: CellRange, line: u64) {
        self.merges.push((range, line));
    }

    /// How many ranges the sheet holds.
    pub(super) fn merge_count(&self) -> usize {
        self.merges.len()
    }

    /// How many runs of columns have a width.
    pub(super) fn run_count(&self) -> usize {
        self.widths.len()
    }

    /// Gives the columns `first` to `last` the width `width`, in place of the
    /// widths the runs they overlap had.
    pub(super) fn column_width(&mut self, first: u16, last: u16, width: f64) {
        self.widths.set(first, last, width);
    }

    /// Freezes `panes`, in place of the panes an earlier op froze.
    pub(super) fn freeze(&mut self, panes: FrozenPanes) {
        self.panes = Some(panes);
    }

    /// Sets the range of the auto filter, or no filter for `None`, in place of
    /// an earlier op's; the op is on line `line`.
    pub(super) fn auto_filter(&mut self, range: Option<CellRange>, line: u64) {
        self.auto_filter = range.map(|range| (range, line));
    }

    /// Protects the sheet as `protection` says, in place of an earlier op's.
    pub(super) fn protect(&mut self, protection: SheetProtection) {
        self.protection = Some(protection);
    }

    /// Writes the layout into `sheet`, to which `tables` are added. The columns
    /// of the same width that follow one another are one `col`.
    ///
    /// # Errors
    ///
    /// `merge_overlap` at the line of the op whose range overlaps one before
    /// it; then `merge_table` at the line of the op whose range overlaps a
    /// table, and `auto_filter_table` at the line of the last `autoFilter` op
    /// when its range does; the engine's failure when it refuses a value the
    /// ops were checked for.
    pub(super) fn apply(
        self,
        sheet: &mut NewWorksheet,
        tables: &[PlacedTable],
    ) -> Result<(), Stop> {
        sheet.columns = columns(self.runs())?;
        sheet.panes = self.panes;
        sheet.auto_filter = self.auto_filter.map(|(range, _)| range);
        sheet.protection = self.protection;
        sheet.merges = merges(&self.merges)?;
        let taken = |&(range, line): &(CellRange, u64)| Taken {
            range,
            line: Some(line),
        };
        off_merges(&self.merges.iter().map(taken).collect::<Vec<_>>(), tables)?;
        let filters: Vec<Taken> = self.auto_filter.iter().map(taken).collect();
        off_filters(&filters, tables)
    }

    /// The columns that have a width as `(first, last, width)`, the columns of
    /// the same width that follow one another being one run.
    fn runs(&self) -> Vec<(u16, u16, f64)> {
        let mut runs: Vec<(u16, u16, f64)> = Vec::new();
        for (first, last, width) in self.widths.iter() {
            match runs.last_mut() {
                Some((_, end, run)) if *end + 1 == first && run.to_bits() == width.to_bits() => {
                    *end = last;
                }
                _ => runs.push((first, last, width)),
            }
        }
        runs
    }
}

/// The `cols` of the runs of columns `runs`, none for no run.
///
/// # Errors
///
/// The engine's failure when it refuses a width or the columns of the runs,
/// which the ops were checked for.
fn columns(runs: Vec<(u16, u16, f64)>) -> Result<Option<Columns>, Stop> {
    if runs.is_empty() {
        return Ok(None);
    }
    let widths = (runs.into_iter())
        .map(|(first, last, width)| ColumnWidth::new(first, last, width))
        .collect::<Result<Vec<_>, _>>()
        .map_err(engine_failure)?;
    Columns::new(widths).map(Some).map_err(engine_failure)
}

/// The `Stop` for an error of the engine that the ops were checked for.
fn engine_failure(error: SheetError) -> Stop {
    Stop::io(error.to_string())
}

/// The `mergeCells` of the ranges `merges`, each with the line of its op, none
/// for no range.
fn merges(merges: &[(CellRange, u64)]) -> Result<Option<MergedCells>, Stop> {
    if merges.is_empty() {
        return Ok(None);
    }
    let ranges = merges.iter().map(|(range, _)| *range).collect();
    let made = MergedCells::new(ranges).map_err(|error| overlap_stop(merges, &error));
    made.map(Some)
}

/// The `Stop` for the error `error` of `MergedCells::new` of the ranges
/// `merges`, each with the line of its op.
fn overlap_stop(merges: &[(CellRange, u64)], error: &SheetError) -> Stop {
    let Some((range, other)) = overlap(error) else {
        return Stop::io(error.to_string());
    };
    let earlier = merges.iter().position(|(range, _)| *range == other);
    let after = earlier.map_or(0, |position| position + 1);
    let later = merges.iter().skip(after).find(|(r, _)| *r == range);
    let Some((_, line)) = later else {
        // The engine reports ranges that `merges` holds, so a range that is
        // not found is a mistake of the engine, not of the op.
        return Stop::io(error.to_string());
    };
    let reason = OpRefusal::MergeOverlap;
    Stop::refused(*line, "merge", "/range", reason, &other.to_string())
}

/// The range that overlaps and the range it overlaps, when `error` is the
/// error for two ranges that share a cell.
fn overlap(error: &SheetError) -> Option<(CellRange, CellRange)> {
    match error {
        SheetError::MergeOverlap { range, other } => Some((*range, *other)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
