//! The `appendRows` and `replaceRows` ops of an [`ExistingSheet`]: rows
//! written to a worksheet the workbook had, after its rows or in place of
//! them, and what the ops that change the rows of the sheet refuse after an
//! `appendRows` or `replaceRows` op named the sheet.
//!
//! Both ops take the keys of `rows` (`sheet`, `columns` and `rows`), read as
//! `rows` reads them (the values of the rows are not counted toward the values
//! an op may hold), and write to a sheet the workbook had; on a sheet the
//! session added they are `rows_on_added_sheet`, and `rows` on a sheet the
//! workbook had is `rows_on_existing_sheet`. The rows are pushed to a writer
//! as the ops are read, as for a sheet the session added, and given to the
//! `SheetEdit` when the session saves, so the memory does not grow with the
//! rows. A sheet that has a writer counts toward the 8 sheets a session may
//! write rows to (`sheets_with_rows_too_many`); an op with no row makes no
//! writer. Each op that succeeds asks for the workbook to be calculated when it
//! is opened, also an op that gives no row.
//!
//! - `appendRows` writes its rows after the last row of the sheet: the greatest
//!   of the last row of the part, the last row of the cells and row heights the
//!   ops before it wrote and of the ranges of the `merge` ops with
//!   `clearValues` before it, and the last row of the cells whose format is
//!   held until the session saves (`formats.rs`). Each `appendRows` op of the
//!   sheet computes that row again, because a `cell`, an `addTable` or a
//!   `rowHeight` between two `appendRows` ops may have written to a later row,
//!   and a `merge` with `clearValues` between them may have a range that ends
//!   at a later row; the op raises the last row of the stream of the sheet to
//!   it. Once a row is written, the last row of the sheet is never after the
//!   last row of the stream (the ops on a row not above the first row written
//!   are `row_in_appended_rows`), so the computed row no longer raises it. A
//!   row that leaves out its `row` is the row after the one before it, and a
//!   row that gives it is `row_out_of_order` (with `row` and `lastRow`) when it
//!   is not after the last row given: the row before it, or, for the first row
//!   of the op, the greater of the last row of the sheet and the last row an
//!   earlier `appendRows` op gave (with or without a cell). The first row
//!   written is the first with a cell or a height; a `cell`, a `rowHeight`, an
//!   `addTable` or a `merge` with `clearValues` that writes to a row not above
//!   `firstRow` is `row_in_appended_rows` (with `row` and `firstRow`), and such
//!   an op on a row above `firstRow` is applied. The range of a table right
//!   above the rows ends at the last of them when the session saves
//!   (`tables/follow.rs`).
//! - `replaceRows` writes its rows in place of the rows of the sheet: the first
//!   row of the first `replaceRows` op is row 1 when it leaves out its `row`,
//!   and the rows of a later `replaceRows` op follow the last row of the
//!   `replaceRows` op before it. After it, a `cell`, a `rowHeight`, an
//!   `appendRows`, an `addTable` and a `merge` with `clearValues` are
//!   `rows_replaced`; `merge`, `unmerge`, `columnWidth`, `freezePanes`,
//!   `autoFilter`, `protectSheet` and `unprotectSheet` are accepted. It is
//!   `rows_edited` after a `cell`, a `rowHeight`, an `appendRows`, an
//!   `addTable` or a `merge` with `clearValues` for the sheet before the
//!   `replaceRows` op, and then `table_header` for a sheet that has a table
//!   with a header row (the rows replace the header cells too; hint: the `ref`
//!   of the first such table), unless it is the one table of the sheet, no
//!   other relationship of the package targets its part, its range can be
//!   changed and the rows hold the names of its columns in its header
//!   (`replaced.rs`).
//!   `appendRows` has no such check: its rows are after the last row of the
//!   part, and the header of a table is in the rows the part has.
//!
//! The entry of the sheet in the result's `sheets` gives `rowsOp`, the op that
//! named the sheet, and `firstRow` and `lastRow`, the first and last row the
//! `appendRows` or `replaceRows` ops wrote.

use super::headers::header_refusal;
use super::replaced::ReplacedTable;
use super::{ExistingSheet, engine};
use crate::rows::Lookups;
use crate::write::op_run::Run;
use crate::write::report::RowsOp;
use crate::write::row_stream::{Maker, Start, Stream, batch};
use crate::write::stop::{Extra, Stop};
use crate::write::tables::RowCells;
use crate::write::totals::Totals;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::SpooledRows;
use xlsx_graft_write::sheet::SheetEdit;

/// The rows the session wrote to a sheet the workbook had.
pub(super) struct SheetRows<'s> {
    /// The first `appendRows` or `replaceRows` op that named the sheet; `None`
    /// while no such op has named it.
    op: Option<RowsOp>,
    /// The writer of the rows, made when an op gives the first row.
    stream: Option<Stream<'s>>,
    /// The table that gets the rows of the `replaceRows` ops.
    pub(super) table: Option<ReplacedTable>,
}

/// The rows the `appendRows` or `replaceRows` ops wrote to a sheet, when the
/// session saves: the op that named the sheet, the first and last row written
/// (`None` for no row), where their cells are (`None` for no cell), and what
/// the rows have in the header row of the table that gets them (empty when they
/// have no such row, or no table gets them).
pub(in super::super) struct RowsWritten {
    pub(in super::super) op: RowsOp,
    pub(in super::super) rows: Option<(u32, u32)>,
    pub(super) cells: Option<RowCells>,
    pub(super) header: Vec<Option<String>>,
}

impl SheetRows<'_> {
    /// A sheet no op wrote rows to.
    pub(super) fn new() -> Self {
        Self {
            op: None,
            stream: None,
            table: None,
        }
    }

    /// `1` when the sheet has a writer, which the session counts toward its
    /// sheets with rows; `0` otherwise.
    pub(super) fn held(&self) -> usize {
        usize::from(self.stream.is_some())
    }

    /// Refuses the op `run` that writes to the row `row` when the rows of the
    /// sheet are replaced or the row is not above the first row appended.
    /// `pointers` are the pointers of the refusals `rows_replaced` and
    /// `row_in_appended_rows`.
    ///
    /// # Errors
    ///
    /// `rows_replaced` after `replaceRows`; `row_in_appended_rows` after
    /// `appendRows`, for a row that is not above the first row it wrote.
    pub(super) fn refusal(
        &self,
        run: &Run<'_>,
        row: u32,
        pointers: (&str, &str),
    ) -> Result<(), Stop> {
        let (replaced, appended) = pointers;
        let first = self.stream.as_ref().and_then(Stream::first_row);
        match (self.op, first) {
            (Some(RowsOp::ReplaceRows), _) => Err(Stop::refused(
                run.line,
                run.op,
                replaced,
                OpRefusal::RowsReplaced,
                "",
            )),
            (Some(RowsOp::AppendRows), Some(first)) if row >= first => {
                let extra = Extra {
                    row: Some(u64::from(row)),
                    first_row: Some(u64::from(first)),
                    ..Extra::default()
                };
                let reason = OpRefusal::RowInAppendedRows;
                Err(Stop::refused_with(
                    run.line, run.op, appended, reason, "", extra,
                ))
            }
            _ => Ok(()),
        }
    }

    /// Gives the rows to `edit`, as the session saves: the rows of `appendRows`
    /// are appended, those of `replaceRows` replace the rows of the sheet
    /// (with an empty list of rows when no `replaceRows` op gave a row).
    /// `maker` makes the writer of that list.
    ///
    /// # Errors
    ///
    /// The error of finishing the writer of the rows, and the error of
    /// `SheetEdit::append_rows` or `SheetEdit::replace_rows`; the checks made
    /// when each op was applied are meant to rule out both.
    pub(super) fn finish(
        self,
        edit: &mut SheetEdit,
        maker: &Maker<'_>,
    ) -> Result<Option<RowsWritten>, Stop> {
        let Some(op) = self.op else {
            return Ok(None);
        };
        let header = self.stream.as_ref().and_then(Stream::header);
        let header = header.map(|header| header.names().to_vec());
        let given = self.stream.map(Stream::finish).transpose();
        let given = given.map_err(Stop::from)?;
        let spooled = match (op, given) {
            (RowsOp::ReplaceRows, None) => Some(maker.writer().finish().map_err(Stop::from)?),
            (_, given) => given,
        };
        let rows = spooled.as_ref().and_then(SpooledRows::rows);
        let cells = spooled.as_ref().and_then(RowCells::of);
        match (op, spooled) {
            (RowsOp::AppendRows, Some(spooled)) => engine(edit.append_rows(spooled))?,
            (RowsOp::ReplaceRows, Some(spooled)) => engine(edit.replace_rows(spooled))?,
            (_, None) => {}
        }
        Ok(Some(RowsWritten {
            op,
            rows,
            cells,
            header: header.unwrap_or_default(),
        }))
    }
}

impl<'s> ExistingSheet<'s> {
    /// Writes the rows of the batch on the line `line` after the last row of
    /// the sheet. `lookups` gives the cell format of a style name; `totals`
    /// counts the sheets the session writes rows to.
    ///
    /// # Errors
    ///
    /// `rows_replaced` after `replaceRows`, `op_invalid` for what the batch
    /// holds that is not valid, `row_out_of_order` for a row not after the row
    /// before it or, for the first row of the op, the greater of the last row
    /// of the sheet and the last row an earlier `appendRows` op gave,
    /// `date_out_of_range` for a date with no serial date-time, and
    /// `sheets_with_rows_too_many` when the op gives the first row of the sheet
    /// and the session already writes rows to 8 sheets.
    pub(super) fn append_rows(
        &mut self,
        run: &mut Run<'_>,
        line: &[u8],
        lookups: &Lookups<'_>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        if self.rows.op == Some(RowsOp::ReplaceRows) {
            let reason = OpRefusal::RowsReplaced;
            return Err(Stop::refused(run.line, run.op, "", reason, ""));
        }
        let after = self.edit.last_row().max(self.formats.last_row());
        self.rows.op = Some(RowsOp::AppendRows);
        if let Some(stream) = &mut self.rows.stream {
            stream.follow(after);
        }
        self.push_rows(run, line, lookups, Start::after(after), totals)?;
        self.edited = true;
        run.formulas = true;
        Ok(())
    }

    /// Writes the rows of the batch on the line `line` in place of the rows of
    /// the sheet, from row 1.
    ///
    /// # Errors
    ///
    /// `rows_edited` after an op that changed the rows; `table_header` for a
    /// sheet that has a table with a header row (`headers.rs`) and not one that
    /// can get the rows (`replaced.rs`); `row_out_of_order` for a row not after
    /// the row before it or, for the first row of a later `replaceRows`, the
    /// last row of the `replaceRows` op before it; and `op_invalid`,
    /// `date_out_of_range` and `sheets_with_rows_too_many` as
    /// [`append_rows`](Self::append_rows) gives them.
    pub(super) fn replace_rows(
        &mut self,
        run: &mut Run<'_>,
        line: &[u8],
        lookups: &Lookups<'_>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        if self.edited {
            let reason = OpRefusal::RowsEdited;
            return Err(Stop::refused(run.line, run.op, "", reason, ""));
        }
        if self.rows.op.is_none() {
            self.rows.table = ReplacedTable::of(self.edit.tables(), run.line);
        }
        if self.rows.table.is_none() {
            header_refusal(&self.headers, None, run, "")?;
        }
        self.rows.op = Some(RowsOp::ReplaceRows);
        let header = self.rows.table.as_ref().map(|table| table.header);
        self.push_rows(run, line, lookups, Start { after: 0, header }, totals)?;
        run.formulas = true;
        Ok(())
    }

    /// Pushes the rows of the line `line` to the writer of the sheet, which
    /// is made, from `start`, when the first row is pushed.
    fn push_rows(
        &mut self,
        run: &mut Run<'_>,
        line: &[u8],
        lookups: &Lookups<'_>,
        start: Start,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let maker = &self.maker;
        let open = &mut |run: &Run<'_>| {
            totals.open_rows_sheet(run)?;
            Ok(maker.writer())
        };
        batch(line, lookups, &mut self.rows.stream, start, open, run)
    }
}

#[cfg(test)]
mod tests;
