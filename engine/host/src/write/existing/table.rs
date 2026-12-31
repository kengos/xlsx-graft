//! The `addTable` op of an [`ExistingSheet`]: the names of the columns are
//! written to the header cells, and the table is held until the session saves
//! (`tables.rs`).
//!
//! The op writes values as a `cell` op with a tag does: the formats of the
//! header cells are kept, the workbook is calculated when it is opened, a
//! later `replaceRows` is `rows_edited`, and a header cell that a formula of
//! the part owns is `cell_in_formula`, at the `/at` of the op. The header cells
//! are then those of a table of the sheet: a later `cell` op that writes a
//! value to one, and a later `merge` with `clearValues` that clears one, is
//! `table_header`, with the range of the header as its hint.

use super::headers::Header;
use super::{ExistingSheet, engine};
use crate::write::content_op::AddTable;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_cell::CellValue;

impl ExistingSheet<'_> {
    /// Applies the `addTable` op of `run`, which adds `table`. `totals` counts
    /// the tables the session adds in all, and their columns.
    ///
    /// # Errors
    ///
    /// `rows_replaced` after a `replaceRows` op and `row_in_appended_rows` for
    /// a header that is not above the first row an `appendRows` op wrote (see
    /// `rows.rs`); `tables_too_many` and `table_columns_too_many` when the
    /// session would add more than the most.
    pub(super) fn add_table(
        &mut self,
        run: &mut Run<'_>,
        table: AddTable,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        self.rows.refusal(run, table.at.row(), ("", "/at"))?;
        totals.add_table(run, table.columns.len())?;
        for (cell, name) in table.header_cells() {
            let value = CellValue::String(name);
            // The name of a column is shorter than the most a cell holds, so
            // no text is cut.
            let _ = engine(self.edit.set_cell(cell, &value, None, self.system))?;
            self.lines.insert(cell, (run.line, "addTable"));
        }
        self.edited = true;
        run.formulas = true;
        let header = table.header();
        self.headers.push(Header {
            cells: header,
            hint: header,
        });
        self.tables.hold(table, run.line);
        Ok(())
    }
}
