//! What the sheets of a session may hold in all, and [`Totals`], the counts
//! the limits are held against. A session keeps what each sheet holds until it
//! saves, so the limits are on the session and not on each sheet.

use super::AddedSheet;

/// The most merged ranges the sheets of a session hold in all: the most one
/// sheet may hold in Excel, which `MergedCells::new` also refuses.
pub(super) const MAX_MERGES: usize = 262_144;

/// The most runs of columns that have a width the sheets of a session hold in
/// all.
pub(super) const MAX_COLUMN_RUNS: usize = 65_536;

/// The most sheets of a session that are written rows at once: each holds the
/// state of a compressor and a buffer, about 0.45 MiB, until the session
/// saves.
pub(super) const MAX_SHEETS_WITH_ROWS: usize = 8;

/// What the sheets of a session that were added and not deleted hold in all.
#[derive(Default)]
pub(in super::super) struct Totals {
    /// The merged ranges.
    pub(super) merges: usize,
    /// The runs of columns that have a width.
    pub(super) column_runs: usize,
    /// The sheets that were written a row or a cell.
    pub(super) sheets_with_rows: usize,
}

impl Totals {
    /// Stops counting what `sheet`, which the session deleted, held.
    pub(in super::super) fn remove(&mut self, sheet: &AddedSheet<'_>) {
        self.merges -= sheet.merge_count();
        self.column_runs -= sheet.column_run_count();
        self.sheets_with_rows -= usize::from(sheet.has_rows());
    }
}
