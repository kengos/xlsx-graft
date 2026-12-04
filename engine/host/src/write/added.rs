//! [`AddedSheet`]: a sheet the session added, which the `rows`, `cell`,
//! `merge`, `columnWidth`, `freezePanes` and `protectSheet` ops write to.
//!
//! The rows are pushed to a [`RowsWriter`](xlsx_graft_write::RowsWriter) as
//! the ops give them, by `row_stream`, and the rest of the layout is held in
//! `layout.rs` until the sheet is finished when the session saves. Both go
//! into the [`NewWorksheet`](xlsx_graft_write::sheet::NewWorksheet) that was given to the workbook when the sheet
//! was added, which the session shares with the sheet through [`Shared`].

mod cells;
mod layout;
mod refusal;
mod shared;

use super::op_run::Run;
use super::row_stream::{Maker, Stream};
use super::stop::Stop;
use super::totals::{Held, Totals};
use layout::Layout;
use xlsx_graft_write::sheet::CellRange;

pub(super) use refusal::{AddedOp, accepted};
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

    /// Applies the op `op`. `styles` gives the cell format of a style name;
    /// `totals` counts what the session's sheets hold in all.
    ///
    /// # Errors
    ///
    /// The `Stop` of the op, as [`rows`](Self::rows), [`cell`](Self::cell),
    /// [`merge`](Self::merge) and [`column_width`](Self::column_width) say.
    pub(in super::super) fn apply(
        &mut self,
        run: &mut Run<'_>,
        op: AddedOp,
        styles: &dyn Fn(&str) -> Option<u32>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        match op {
            AddedOp::Rows(line) => self.rows(run, &line, styles, totals),
            AddedOp::Cell(cell) => self.cell(run, cell.at, &cell.tagged, styles, totals),
            AddedOp::Merge(range) => self.merge(run, range, totals),
            AddedOp::ColumnWidth(first, last, width) => {
                self.column_width(run, (first, last, width), totals)
            }
            AddedOp::Freeze(panes) => {
                self.layout.freeze(panes);
                Ok(())
            }
            AddedOp::Protect(protection) => {
                self.layout.protect(protection);
                Ok(())
            }
        }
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
