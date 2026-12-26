//! What the sheets of a session may hold in all, and [`Totals`], the counts
//! the limits are held against. A session keeps what each sheet holds until it
//! saves, so the limits are on the session and not on each sheet.

use super::op_run::Run;
use super::stop::{Extra, Stop};
use xlsx_graft_diagnostics::OpRefusal;

/// The most merged ranges the sheets of a session hold in all: the most one
/// sheet may hold in Excel, which `MergedCells::new` also refuses.
pub(super) const MAX_MERGES: usize = 262_144;

/// The most runs of columns that have a width the sheets of a session hold in
/// all.
pub(super) const MAX_COLUMN_RUNS: usize = 65_536;

/// The most rows of the sheets of a session that an op gave a height, in all:
/// the session keeps the number of each until it saves.
pub(super) const MAX_ROW_HEIGHTS: usize = 65_536;

/// The most data validations the `dataValidation` ops of a session add to its
/// sheets in all: the session holds each until it saves. It is also the most
/// one list of a sheet holds in Excel, so the two limits are one number.
pub(super) const MAX_DATA_VALIDATIONS: usize = 65_534;

/// The most conditional format rules the `conditionalFormat` ops of a session
/// add to its sheets in all: the session holds each until it saves.
pub(super) const MAX_CONDITIONAL_FORMATS: usize = 65_536;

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
    /// The data validations that `dataValidation` ops added.
    pub(super) validations: usize,
    /// The conditional format rules that `conditionalFormat` ops added.
    pub(super) conditional_formats: usize,
}

/// What one sheet of a session holds: the counts [`Totals`] adds up.
pub(super) struct Held {
    /// The merged ranges.
    pub(super) merges: usize,
    /// The runs of columns that have a width.
    pub(super) column_runs: usize,
    /// `1` when the sheet was written a row or a cell, else `0`.
    pub(super) sheets_with_rows: usize,
    /// The rows that an op gave a height.
    pub(super) row_heights: usize,
    /// The data validations that `dataValidation` ops added.
    pub(super) validations: usize,
    /// The conditional format rules that `conditionalFormat` ops added.
    pub(super) conditional_formats: usize,
}

impl Totals {
    /// Subtracts `held`, what a sheet the session deleted held, from the
    /// counts.
    pub(super) fn remove(&mut self, held: Held) {
        self.merges -= held.merges;
        self.column_runs -= held.column_runs;
        self.sheets_with_rows -= held.sheets_with_rows;
        self.row_heights -= held.row_heights;
        self.validations -= held.validations;
        self.conditional_formats -= held.conditional_formats;
    }

    /// Counts one more data validation, for the op `run`.
    ///
    /// # Errors
    ///
    /// `data_validations_too_many` when the sheets of the session hold the
    /// most already; nothing is counted then.
    pub(super) fn add_validation(&mut self, run: &Run<'_>) -> Result<(), Stop> {
        if self.validations >= MAX_DATA_VALIDATIONS {
            let reason = OpRefusal::DataValidationsTooMany;
            return Err(too_many(run, "", reason, MAX_DATA_VALIDATIONS));
        }
        self.validations += 1;
        Ok(())
    }

    /// Counts one more conditional format rule, for the op `run`.
    ///
    /// # Errors
    ///
    /// `conditional_formats_too_many` when the sheets of the session hold the
    /// most already; nothing is counted then.
    pub(super) fn add_format(&mut self, run: &Run<'_>) -> Result<(), Stop> {
        if self.conditional_formats >= MAX_CONDITIONAL_FORMATS {
            let reason = OpRefusal::ConditionalFormatsTooMany;
            return Err(too_many(run, "", reason, MAX_CONDITIONAL_FORMATS));
        }
        self.conditional_formats += 1;
        Ok(())
    }

    /// Counts one more merged range, for the op `run`.
    ///
    /// # Errors
    ///
    /// `merges_too_many` when the sheets of the session hold the most ranges
    /// already; nothing is counted then.
    pub(super) fn add_merge(&mut self, run: &Run<'_>) -> Result<(), Stop> {
        if self.merges >= MAX_MERGES {
            let reason = OpRefusal::MergesTooMany;
            return Err(too_many(run, "/range", reason, MAX_MERGES));
        }
        self.merges += 1;
        Ok(())
    }

    /// Changes the count of the runs of columns that have a width by what the
    /// op `run` changed on one sheet: the sheet held `before` runs before the
    /// op and holds `after` runs now. The count is changed before it is
    /// compared with `MAX_COLUMN_RUNS`, and stays changed when the op is
    /// refused.
    ///
    /// # Errors
    ///
    /// `column_widths_too_many` when the sheets of the session hold more than
    /// the most runs.
    pub(super) fn count_column_runs(
        &mut self,
        before: usize,
        after: usize,
        run: &Run<'_>,
    ) -> Result<(), Stop> {
        self.column_runs = self.column_runs + after - before;
        if self.column_runs > MAX_COLUMN_RUNS {
            let reason = OpRefusal::ColumnWidthsTooMany;
            return Err(too_many(run, "/columns", reason, MAX_COLUMN_RUNS));
        }
        Ok(())
    }

    /// Counts a sheet that is written its first row or cell, for the op
    /// `run`.
    ///
    /// # Errors
    ///
    /// `sheets_with_rows_too_many` when the session writes rows to the most
    /// sheets already; nothing is counted then.
    pub(super) fn open_rows_sheet(&mut self, run: &Run<'_>) -> Result<(), Stop> {
        if self.sheets_with_rows >= MAX_SHEETS_WITH_ROWS {
            let reason = OpRefusal::SheetsWithRowsTooMany;
            return Err(too_many(run, "/sheet", reason, MAX_SHEETS_WITH_ROWS));
        }
        self.sheets_with_rows += 1;
        Ok(())
    }

    /// Checks the op `run` that gives a row a height: `uncounted` is whether
    /// no op gave that row a height before. Nothing is counted.
    ///
    /// # Errors
    ///
    /// `row_heights_too_many` when `uncounted` is true and the sheets of the
    /// session hold `MAX_ROW_HEIGHTS` rows that an op gave a height already.
    pub(super) fn row_height_refusal(&self, uncounted: bool, run: &Run<'_>) -> Result<(), Stop> {
        if uncounted && self.row_heights >= MAX_ROW_HEIGHTS {
            let reason = OpRefusal::RowHeightsTooMany;
            return Err(too_many(run, "/row", reason, MAX_ROW_HEIGHTS));
        }
        Ok(())
    }
}

/// The `Stop` for the op `run` that would take what the sheets of the session
/// hold in all past `max`: the refusal `reason`, at `pointer` of the op.
fn too_many(run: &Run<'_>, pointer: &str, reason: OpRefusal, max: usize) -> Stop {
    let extra = Extra {
        max: u64::try_from(max).ok(),
        ..Extra::default()
    };
    Stop::refused_with(run.line, run.op, pointer, reason, "", extra)
}

#[cfg(test)]
mod tests;
