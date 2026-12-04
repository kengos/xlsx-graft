//! [`AddedSheet`]: a sheet the session added, which the `rows`, `cell`,
//! `merge`, `columnWidth`, `freezePanes` and `protectSheet` ops write to.
//!
//! The rows are pushed to a [`RowsWriter`](xlsx_graft_write::RowsWriter) as
//! the ops give them, by `row_stream`, and the rest of the layout is held in
//! `layout.rs` until the sheet is finished when the session saves. Both go
//! into the [`NewWorksheet`](xlsx_graft_write::sheet::NewWorksheet) that was given to the workbook when the sheet
//! was added, which the session shares with the sheet through [`Shared`].

mod layout;
mod refusal;
mod shared;

use super::fields::OpFault;
use super::op_run::{Cut, Run};
use super::row_stream::{self, Maker, Stream};
use super::rows_fault;
use super::stop::{Extra, Stop};
use super::totals::{Held, Totals};
use crate::rows::cell::decode;
use crate::rows::raw::RawCell;
use layout::Layout;
use refusal::cell_stop;
use serde_json::Value;
use xlsx_graft_cell::{CellRef, CellValue, Written};
use xlsx_graft_diagnostics::{OpReason, OpRefusal};
use xlsx_graft_write::RowCell;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetProtection};

pub(super) use shared::{Shared, SharedSheet};

/// A sheet the session added.
pub(super) struct AddedSheet<'s> {
    /// The sheet's name now (a `renameSheet` changes it).
    pub(super) name: String,
    shared: Shared,
    maker: Maker<'s>,
    /// The writer of the rows, made by the first `rows` or `cell`.
    stream: Option<Stream<'s>>,
    layout: Layout,
}

impl<'s> AddedSheet<'s> {
    /// The sheet `name`, whose worksheet is `shared`.
    pub(super) fn new(name: &str, shared: Shared, maker: Maker<'s>) -> Self {
        Self {
            name: name.to_owned(),
            shared,
            maker,
            stream: None,
            layout: Layout::default(),
        }
    }

    /// The writer of the rows, opened when it is first needed.
    ///
    /// # Errors
    ///
    /// `sheets_with_rows_too_many` when the writer is to be opened and the
    /// session writes rows to the most sheets already.
    fn stream(&mut self, run: &Run<'_>, totals: &mut Totals) -> Result<&mut Stream<'s>, Stop> {
        let maker = &self.maker;
        Stream::opened(&mut self.stream, || {
            totals.open_rows_sheet(run)?;
            Ok(maker.writer())
        })
    }

    /// What the sheet holds, for [`Totals::remove`] when the session deletes
    /// it.
    pub(super) fn held(&self) -> Held {
        Held {
            merges: self.layout.merge_count(),
            column_runs: self.layout.run_count(),
            sheets_with_rows: usize::from(self.stream.is_some()),
            row_heights: 0,
        }
    }

    /// Writes the rows of the batch the line `line` holds, a row without a
    /// `row` following the last row given. `styles` gives the cell format of a
    /// style name. The line is read one row at a time, and each row is pushed
    /// to the sheet's writer as it is read, so the rows before the one that
    /// has a fault are written when the fault is found.
    ///
    /// # Errors
    ///
    /// `op_invalid` for what the batch holds that is not valid;
    /// `row_out_of_order` and `date_out_of_range` for what the sheet refuses;
    /// `sheets_with_rows_too_many` for the sheet that is the first past the
    /// most the session writes rows to (`totals` counts them), when its first
    /// row is read.
    pub(super) fn rows(
        &mut self,
        run: &mut Run<'_>,
        line: &[u8],
        styles: &dyn Fn(&str) -> Option<u32>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        // An op that has no row still closes the row the `cell` ops opened.
        if let Some(stream) = self.stream.as_mut() {
            stream.close().map_err(Stop::from)?;
        }
        let maker = &self.maker;
        row_stream::batch(
            line,
            styles,
            &mut self.stream,
            &mut |run| {
                totals.open_rows_sheet(run)?;
                Ok(maker.writer())
            },
            run,
        )
    }

    /// Writes the cell at `at` whose JSON is `tagged` (see
    /// [`CellOp`](super::content_op::CellOp)), which must be after the rows and
    /// cells given. `styles` gives the cell format of a style name.
    ///
    /// # Errors
    ///
    /// `op_invalid` for a value that is not valid, `cell_behind_rows` for a
    /// cell that is not after the last given, `date_out_of_range` for a date
    /// the date system cannot hold, `sheets_with_rows_too_many` as for
    /// [`rows`](Self::rows).
    pub(super) fn cell(
        &mut self,
        run: &mut Run<'_>,
        at: CellRef,
        tagged: &Value,
        styles: &dyn Fn(&str) -> Option<u32>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let invalid = |fault| Stop::in_op(run.line, run.op, rows_fault::of_cell(&fault));
        let raw = RawCell::of(tagged);
        let decoded = decode(&raw, None, styles).map_err(invalid)?;
        let (style, value) = decoded.unwrap_or((None, CellValue::Empty));
        if style.is_none() && value == CellValue::Empty {
            let fault = OpFault::at(OpReason::Required, "", "value");
            return Err(Stop::in_op(run.line, run.op, fault));
        }
        let (row, column) = (at.row(), at.column());
        let stream = self.stream(run, totals)?;
        let last = stream.last_row();
        let open = stream.open_column();
        let behind_in_row = !open.is_some_and(|open| column > open);
        if row < last || (row == last && behind_in_row) {
            let last_column = open.filter(|_| row == last);
            let extra = Extra {
                last_row: Some(u64::from(last)),
                last_column: last_column.map(u64::from),
                ..Extra::default()
            };
            let reason = OpRefusal::CellBehindRows;
            return Err(Stop::refused_with(
                run.line, run.op, "/at", reason, "", extra,
            ));
        }
        let written = stream
            .put(row, &RowCell::new(column, style, value))
            .map_err(|error| cell_stop(error, run))?;
        if written == Written::Truncated {
            run.cuts.push(Cut {
                pointer: String::new(),
                place: at,
            });
        }
        Ok(())
    }

    /// Merges `range`, given by the op on line `run.line`. `totals` counts
    /// the ranges the session's sheets hold in all, which this adds one to.
    ///
    /// # Errors
    ///
    /// `merges_too_many` when the sheets of the session hold the most ranges
    /// already.
    pub(super) fn merge(
        &mut self,
        run: &Run<'_>,
        range: CellRange,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        totals.add_merge(run)?;
        self.layout.merge(range, run.line);
        Ok(())
    }

    /// Gives the columns `first` to `last` the width `width`. `totals` counts
    /// the runs of columns that have a width in all the session's sheets,
    /// which this changes by the runs the op adds and replaces.
    ///
    /// # Errors
    ///
    /// `column_widths_too_many` when the sheets of the session hold more than
    /// the most runs once the op is applied. The op is applied when it is
    /// refused: a refusal ends the session.
    pub(super) fn column_width(
        &mut self,
        run: &Run<'_>,
        (first, last, width): (u16, u16, f64),
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        let before = self.layout.run_count();
        self.layout.column_width(first, last, width);
        totals.count_column_runs(before, self.layout.run_count(), run)
    }

    /// Freezes `panes`.
    pub(super) fn freeze(&mut self, panes: FrozenPanes) {
        self.layout.freeze(panes);
    }

    /// Protects the sheet as `protection` says.
    pub(super) fn protect(&mut self, protection: SheetProtection) {
        self.layout.protect(protection);
    }

    /// Finishes the sheet when the session saves: the open row is pushed and
    /// the rows and the layout go into the worksheet. Returns the first and
    /// last row written, a row with only a height included, and `None` when
    /// the sheet has no row.
    ///
    /// # Errors
    ///
    /// The `Stop` of the writer failing, and `merge_overlap` at the line of
    /// the op whose range overlaps one before it.
    pub(super) fn finish(mut self) -> Result<Option<(u32, u32)>, Stop> {
        let mut rows = None;
        if let Some(stream) = self.stream.take() {
            let spooled = stream.finish().map_err(Stop::from)?;
            rows = spooled.rows();
            self.shared.borrow_mut().rows = Some(spooled);
        }
        self.layout.apply(&mut self.shared.borrow_mut())?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests;
