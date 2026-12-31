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
//!   sheet computes that row again, because a `cell`, a `rowHeight` or an
//!   `addTable` between two `appendRows` ops may have written to a later row, and a `merge` with
//!   `clearValues` between them may have a range that ends at a later row; the
//!   op raises the last row of the stream of the sheet to it. Once a row is
//!   written, the last row of the sheet is never after the last row of the
//!   stream (the ops on a row not above the first row written are
//!   `row_in_appended_rows`), so the computed row no longer raises it. A row
//!   that leaves out its `row` is the row after the one before it, and a row
//!   that gives it is `row_out_of_order` (with `row` and `lastRow`) when it is
//!   not after the last row given: the row before it, or, for the first row of
//!   the op, the greater of the last row of the sheet and the last row an
//!   earlier `appendRows` op gave (with or without a cell). The first row
//!   written is the first with a cell or a height; a `cell`, a `rowHeight`, an
//!   `addTable` or a `merge` with `clearValues` that writes to a row not above `firstRow` is
//!   `row_in_appended_rows` (with `row` and `firstRow`), and such an op on a
//!   row above `firstRow` is applied.
//! - `replaceRows` writes its rows in place of the rows of the sheet: the first
//!   row of the first `replaceRows` op is row 1 when it leaves out its `row`,
//!   and the rows of a later `replaceRows` op follow the last row of the
//!   `replaceRows` op before it. After it, a `cell`, a `rowHeight`, an
//!   `appendRows`, an `addTable` and a `merge` with `clearValues` are `rows_replaced`;
//!   `merge`, `unmerge`, `columnWidth`, `freezePanes`, `autoFilter`,
//!   `protectSheet` and `unprotectSheet` are accepted. It is `rows_edited` after a `cell`, a
//!   `rowHeight`, an `appendRows`, an `addTable` or a `merge` with `clearValues` for the sheet
//!   before the `replaceRows` op, and then `table_header` for a sheet that has
//!   a table with a header row (the rows replace the header cells too; hint:
//!   the `ref` of the first such table), unless it is the only table of the sheet
//!   and can take other rows. The rows such a table gets are compared with it when
//!   the session saves (`follow.rs`). `appendRows` has no such check: its
//!   rows are after the last row of the part, and the header of a table is in
//!   the rows the part has. A table that covers the rows appended is given its
//!   new range when the session saves.
//!
//! The entry of the sheet in the result's `sheets` gives `rowsOp`, the op that
//! named the sheet, and `firstRow` and `lastRow`, the first and last row the
//! `appendRows` or `replaceRows` ops wrote (`rows/written.rs`).

mod written;

use super::ExistingSheet;
use super::headers::header_refusal;
use crate::rows::Lookups;
use crate::write::op_run::Run;
use crate::write::report::RowsOp;
use crate::write::row_stream::{HeaderRow, Start, Stream, batch};
use crate::write::stop::{Extra, Stop};
use crate::write::tables::replaceable;
use crate::write::totals::Totals;
use xlsx_graft_diagnostics::OpRefusal;

pub(in super::super) use written::RowsWritten;

/// The rows the session wrote to a sheet the workbook had.
pub(super) struct SheetRows<'s> {
    /// The first `appendRows` or `replaceRows` op that named the sheet, and its
    /// line; `None` while no such op has named it.
    first: Option<(RowsOp, u64)>,
    /// The writer of the rows, made when an op gives the first row.
    stream: Option<Stream<'s>>,
}

impl SheetRows<'_> {
    /// A sheet no op wrote rows to.
    pub(super) fn new() -> Self {
        Self {
            first: None,
            stream: None,
        }
    }

    /// The kind of op that named the sheet.
    fn op(&self) -> Option<RowsOp> {
        self.first.map(|(op, _)| op)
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
        match (self.op(), first) {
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
        if self.rows.op() == Some(RowsOp::ReplaceRows) {
            let reason = OpRefusal::RowsReplaced;
            return Err(Stop::refused(run.line, run.op, "", reason, ""));
        }
        let after = self.edit.last_row().max(self.formats.last_row());
        (self.rows.first).get_or_insert((RowsOp::AppendRows, run.line));
        if let Some(stream) = &mut self.rows.stream {
            stream.follow(after);
        }
        let start = Start {
            after,
            header: None,
        };
        self.push_rows(run, line, lookups, start, totals)?;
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
    /// sheet that has a table with a header row and whose tables are not the one
    /// that can take other rows ([`replaceable`]), or that keeps a filter, a
    /// merged range or a row where the edit does not see it, has a table part
    /// that gives no range, or shares the part of the table with another
    /// worksheet, since the rows replace the header cells too;
    /// `row_out_of_order` for a row not after the row before it or, for the first row of a later
    /// `replaceRows`, the last row of the `replaceRows` op before it; and
    /// `op_invalid`, `date_out_of_range` and `sheets_with_rows_too_many` as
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
        // The rows replace the header cells too.
        let taken = replaceable(self.edit.tables())
            .filter(|_| self.edit.table_neighbors_known())
            .filter(|table| !self.shared.has(&table.part));
        if taken.is_none() {
            header_refusal(self.edit.table_headers().first(), run, "")?;
        }
        let header = taken.map(|table| HeaderRow::new(table.range));
        (self.rows.first).get_or_insert((RowsOp::ReplaceRows, run.line));
        self.push_rows(run, line, lookups, Start { after: 0, header }, totals)?;
        run.formulas = true;
        Ok(())
    }

    /// Pushes the rows of the line `line` to the writer of the sheet, which
    /// is made with `start` when the first row is pushed.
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
