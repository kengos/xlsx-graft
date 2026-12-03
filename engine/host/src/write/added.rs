//! [`AddedSheet`]: a sheet the session added, which the `rows`, `cell`,
//! `merge`, `columnWidth`, `freezePanes` and `protectSheet` ops write to.
//!
//! The rows are pushed to a [`RowsWriter`](xlsx_graft_write::RowsWriter) as
//! the ops give them, in `stream.rs`, and the rest of the layout is held in
//! `layout.rs` until the sheet is finished when the session saves. Both go
//! into the [`NewWorksheet`](xlsx_graft_write::sheet::NewWorksheet) that was given to the workbook when the sheet
//! was added, which the session shares with the sheet through [`Shared`].

mod layout;
mod limits;
mod refusal;
mod setup;
mod stream;

use super::fields::OpFault;
use super::rows_fault;
use super::stop::{Extra, Stop};
use crate::rows::cell::decode;
use crate::rows::raw::RawCell;
use crate::rows::read_with;
use layout::Layout;
use limits::{MAX_COLUMN_RUNS, MAX_MERGES, MAX_SHEETS_WITH_ROWS};
use refusal::{Pushed, cell_stop, rows_stop, too_many};
use serde_json::Value;
use stream::Stream;
use xlsx_graft_cell::{CellRef, CellValue, Written};
use xlsx_graft_diagnostics::{OpReason, OpRefusal};
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetProtection};
use xlsx_graft_write::{Row, RowCell};

pub(super) use limits::Totals;
pub(super) use setup::{Maker, Shared, SharedSheet};

/// A cell of which a string was cut to the 32,767 UTF-16 code units a cell
/// holds, as the op's place and the cell's reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cut {
    /// The place of the cell in the op as a JSON Pointer: `/rows/3/cells/2`,
    /// and empty for a `cell` op.
    pub(super) pointer: String,
    pub(super) place: CellRef,
}

/// The op being applied: its line and name, and the cut cells it found.
pub(super) struct Run<'a> {
    pub(super) line: u64,
    pub(super) op: &'a str,
    pub(super) cuts: Vec<Cut>,
}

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
        if self.stream.is_none() {
            if totals.sheets_with_rows >= MAX_SHEETS_WITH_ROWS {
                let reason = OpRefusal::SheetsWithRowsTooMany;
                return Err(too_many(run, "/sheet", reason, MAX_SHEETS_WITH_ROWS));
            }
            totals.sheets_with_rows += 1;
        }
        let maker = &self.maker;
        Ok(self
            .stream
            .get_or_insert_with(|| Stream::new(maker.writer())))
    }

    /// Whether the sheet was written a row or a cell.
    pub(super) fn has_rows(&self) -> bool {
        self.stream.is_some()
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
        let last = self.stream.as_ref().map_or(0, Stream::last_row);
        let mut index = 0;
        // The writer is opened by the first row, so a batch with no row opens
        // none and the sheet is not counted as a sheet with rows.
        let mut push = |row: &Row<'_>| -> Result<(), Pushed> {
            let stream = self.stream(run, totals).map_err(Pushed::Stop)?;
            stream.push(row).map_err(Pushed::Write)?;
            let cuts = stream.cut().iter().filter_map(|&column| {
                let place = CellRef::new(column, row.number)?;
                let pointer = format!("/rows/{index}/cells/{}", column.saturating_sub(1));
                Some(Cut { pointer, place })
            });
            run.cuts.extend(cuts);
            index += 1;
            Ok(())
        };
        read_with(line, &["op", "sheet"], styles, last, &mut push)
            .map_err(|error| rows_stop(error, run))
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
        if totals.merges >= MAX_MERGES {
            let reason = OpRefusal::MergesTooMany;
            return Err(too_many(run, "/range", reason, MAX_MERGES));
        }
        self.layout.merge(range, run.line);
        totals.merges += 1;
        Ok(())
    }

    /// How many merged ranges the sheet holds.
    pub(super) fn merge_count(&self) -> usize {
        self.layout.merge_count()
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
        totals.column_runs = totals.column_runs + self.layout.run_count() - before;
        if totals.column_runs > MAX_COLUMN_RUNS {
            let reason = OpRefusal::ColumnWidthsTooMany;
            return Err(too_many(run, "/columns", reason, MAX_COLUMN_RUNS));
        }
        Ok(())
    }

    /// How many runs of columns that have a width the sheet holds.
    pub(super) fn column_run_count(&self) -> usize {
        self.layout.run_count()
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
