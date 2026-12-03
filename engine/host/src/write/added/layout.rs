//! [`Layout`]: what the ops of a sheet the session added say of its merged
//! cells, column widths, frozen panes and protection, held until the sheet is
//! finished and written into its [`NewWorksheet`].

use super::super::column_runs::ColumnRuns;
use super::super::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{
    CellRange, ColumnWidth, Columns, FrozenPanes, MergedCells, NewWorksheet, SheetError,
    SheetProtection,
};

/// The merged ranges, widths, panes and protection of a sheet added.
#[derive(Default)]
pub(super) struct Layout {
    /// The ranges to merge, each with the line of the op that gave it.
    merges: Vec<(CellRange, u64)>,
    /// The columns that have a width, as runs. A later op's width replaces an
    /// earlier one's.
    widths: ColumnRuns<f64>,
    panes: Option<FrozenPanes>,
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

    /// Protects the sheet as `protection` says, in place of an earlier op's.
    pub(super) fn protect(&mut self, protection: SheetProtection) {
        self.protection = Some(protection);
    }

    /// Writes the layout into `sheet`. The columns of the same width that
    /// follow one another are one `col`.
    ///
    /// # Errors
    ///
    /// `merge_overlap` at the line of the op whose range overlaps one before
    /// it; the engine's failure when it refuses a value the ops were checked
    /// for.
    pub(super) fn apply(self, sheet: &mut NewWorksheet) -> Result<(), Stop> {
        sheet.columns = columns(self.runs())?;
        sheet.panes = self.panes;
        sheet.protection = self.protection;
        sheet.merges = merges(&self.merges)?;
        Ok(())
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
