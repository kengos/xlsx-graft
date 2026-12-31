//! The `addTable` op of an [`AddedSheet`]: the header row is written as the
//! `cell` ops write cells, after the rows and cells given, and the table is
//! held until the session saves. The rows of the table are the ones the ops
//! after it write.

use super::AddedSheet;
use crate::write::content_op::TableOp;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_cell::CellValue;
use xlsx_graft_write::RowCell;

impl AddedSheet<'_> {
    /// Adds the table `table`. `totals` counts the tables and the columns the
    /// session adds in all.
    ///
    /// # Errors
    ///
    /// `tables_too_many` and `table_columns_too_many`; `cell_behind_rows` for
    /// a header that is not after the last row or cell given, and
    /// `sheets_with_rows_too_many`, as for a `cell` op.
    pub(super) fn add_table(
        &mut self,
        run: &Run<'_>,
        table: TableOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.add_table(table.columns.len(), run)?;
        // The name of a column is shorter than what a cell holds, so none is
        // cut.
        for (at, name) in table.header_cells() {
            let cell = RowCell::new(at.column(), None, CellValue::String(name));
            self.put(run, at.row(), &cell, totals).map(drop)?;
        }
        self.tables.hold(run.line, table);
        Ok(())
    }
}
