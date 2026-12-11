//! The `columnWidth`, `rowHeight` and `freezePanes` ops of an
//! [`ExistingSheet`]: the width of a run of columns, the height of a row and
//! the panes the sheet freezes. `totals` counts the runs and rows the session
//! gave a width or a height.

use super::{ExistingSheet, engine};
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_write::sheet::FrozenPanes;

impl ExistingSheet<'_> {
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
    pub(super) fn column_width(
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
    /// `rows_replaced` after a `replaceRows` op and `row_in_appended_rows` for
    /// a row that is not above the first row an `appendRows` op wrote (see
    /// `rows.rs`);
    /// `row_heights_too_many` for a row not counted yet when the session
    /// holds the most rows already.
    pub(super) fn row_height(
        &mut self,
        run: &Run<'_>,
        row: u32,
        height: Option<f64>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        self.rows.refusal(run, row, ("", "/row"))?;
        self.edited = true;
        totals.row_height_refusal(!self.heights.contains(&row), run)?;
        engine(self.edit.set_row_height(row, height))?;
        totals.row_heights += usize::from(self.heights.insert(row));
        Ok(())
    }

    /// Freezes `panes`, in place of the panes the sheet has.
    pub(super) fn freeze(&mut self, panes: FrozenPanes) -> Result<(), Stop> {
        engine(self.edit.freeze_panes(panes.rows(), panes.columns()))
    }
}
