//! What the sheets of a session may hold in all, and [`Totals`], the counts
//! the limits are held against. A session keeps what each sheet holds until it
//! saves, so the limits are on the session and not on each sheet.

use super::added::AddedSheet;
use super::existing::ExistingSheet;

/// The most merged ranges the sheets of a session hold in all: the most one
/// sheet may hold in Excel, which `MergedCells::new` also refuses.
pub(super) const MAX_MERGES: usize = 262_144;

/// The most runs of columns that have a width the sheets of a session hold in
/// all.
pub(super) const MAX_COLUMN_RUNS: usize = 65_536;

/// The most rows of the sheets of a session that an op gave a height, in all:
/// the session keeps the number of each until it saves.
pub(super) const MAX_ROW_HEIGHTS: usize = 65_536;

/// The most sheets of a session that are written rows at once: each holds the
/// state of a compressor and a buffer, about 0.45 MiB, until the session
/// saves.
pub(super) const MAX_SHEETS_WITH_ROWS: usize = 8;

/// What the sheets of a session that were added or opened and not deleted
/// hold in all.
#[derive(Default)]
pub(super) struct Totals {
    /// The merged ranges.
    pub(super) merges: usize,
    /// The runs of columns that have a width.
    pub(super) column_runs: usize,
    /// The sheets that were written a row or a cell.
    pub(super) sheets_with_rows: usize,
    /// The rows of the sheets the workbook had that an op gave a height.
    pub(super) row_heights: usize,
}

impl Totals {
    /// Stops counting what `sheet`, which the session deleted, held.
    pub(super) fn remove(&mut self, sheet: &AddedSheet<'_>) {
        self.merges -= sheet.merge_count();
        self.column_runs -= sheet.column_run_count();
        self.sheets_with_rows -= usize::from(sheet.has_rows());
    }

    /// Stops counting what `sheet`, a sheet the workbook had that the
    /// session deleted, held.
    pub(super) fn remove_existing(&mut self, sheet: &ExistingSheet) {
        self.merges -= sheet.merge_count();
        self.column_runs -= sheet.column_run_count();
        self.row_heights -= sheet.row_height_count();
    }
}
