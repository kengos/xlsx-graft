//! The `addTable` op of an [`ExistingSheet`]: the names of its columns are
//! written to the cells of the header row as `cell` ops write values (the
//! format of each cell is kept, the workbook is asked to be calculated when it
//! is opened, and a formula that owns one of the cells is `cell_in_formula` at
//! the `/at` of the op), and the table is held until the session saves.
//!
//! A later op that writes a value to the header is refused: a `cell` op that
//! does, or a `merge` with `clearValues` that clears a cell of it, is
//! `table_header` when it is applied, with the range of the header as the hint.

use super::cells::Writer;
use super::{ExistingSheet, engine};
use crate::write::content_op::TableOp;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::Totals;
use xlsx_graft_cell::CellValue;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::CellRange;

impl ExistingSheet<'_> {
    /// Adds the table `table`. `totals` counts the tables and the columns the
    /// session adds in all.
    ///
    /// # Errors
    ///
    /// `rows_replaced` after a `replaceRows` op and `row_in_appended_rows` for
    /// a header that is not above the first row an `appendRows` op wrote (see
    /// `rows.rs`); `tables_too_many` and `table_columns_too_many`.
    pub(super) fn add_table(
        &mut self,
        run: &mut Run<'_>,
        table: TableOp,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        self.rows.refusal(run, table.at.row(), ("", "/at"))?;
        totals.add_table(table.columns.len(), run)?;
        // The name of a column is shorter than what a cell holds, so none is
        // cut.
        for (at, name) in table.header_cells() {
            let name = CellValue::String(name);
            engine(self.edit.set_cell(at, &name, None, self.system)).map(drop)?;
            let writer = Writer {
                line: run.line,
                op: "addTable",
            };
            self.writers.insert(at, writer);
        }
        self.tables.hold(run.line, table);
        self.edited = true;
        run.formulas = true;
        Ok(())
    }
}

/// Refuses the op `run`, at `pointer`, when it writes to the header `header`
/// of a table added.
///
/// # Errors
///
/// `table_header`, with the range of the header as the hint.
pub(super) fn added_header_refusal(
    header: Option<CellRange>,
    run: &Run<'_>,
    pointer: &str,
) -> Result<(), Stop> {
    header.map_or(Ok(()), |header| {
        let hint = header.to_string();
        let reason = OpRefusal::TableHeader;
        Err(Stop::refused(run.line, run.op, pointer, reason, &hint))
    })
}
