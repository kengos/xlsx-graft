//! [`AddedSheet`]: a sheet the session added, which the `rows`, `cell`,
//! `merge`, `columnWidth`, `freezePanes`, `autoFilter`, `addTable`,
//! `hyperlink`, `note` and `protectSheet` ops write to.
//!
//! The rows are pushed to a [`RowsWriter`](xlsx_graft_write::RowsWriter) as
//! the ops give them, by `row_stream`, and the rest of the layout is held in
//! `layout.rs` until the sheet is finished when the session saves. Both go
//! into the [`NewWorksheet`](xlsx_graft_write::sheet::NewWorksheet) that was given to the workbook when the sheet
//! was added, which the session shares with the sheet through [`Shared`].
//!
//! `rows`, `cell`, `merge`, `columnWidth`, `freezePanes`, `autoFilter`,
//! `addTable`, `hyperlink`, `note` and `protectSheet` write to the sheet they name as `sheet` (letter case aside) when the
//! session added it with `addSheet` and has not deleted it; a `renameSheet`
//! keeps what the sheet holds. A `rows` op that names a sheet the workbook had
//! before the session is refused as `rows_on_existing_sheet`; the other nine
//! write to such a sheet too, as
//! [`ExistingSheet`](super::existing::ExistingSheet) says. A name that is no
//! sheet of the workbook is `sheet_missing`. A sheet the session added holds
//! no value, width, merge, row height or protection to change, so
//! `clearValues: true`, `width: null` and `replaceFormat: true` are refused as
//! `clear_on_added_sheet`, `width_reset_on_added_sheet` and
//! `format_replace_on_added_sheet`, and
//! `unmerge`, `rowHeight` and `unprotectSheet` as `unmerge_on_added_sheet`,
//! `row_height_on_added_sheet` and `unprotect_on_added_sheet`.

mod cells;
mod layout;
mod refusal;
mod shared;
mod tables;

use super::links::{HeldLinks, Link, PlacedLink};
use super::notes::HeldNotes;
use super::op_run::Run;
use super::row_stream::{Maker, Stream};
use super::stop::Stop;
use super::tables::{HeldTables, PlacedTable};
use super::totals::{Held, LinkedSheet, Totals};
use crate::rows::Lookups;
use layout::Layout;
use xlsx_graft_write::notes::Note;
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
    /// The tables `addTable` ops added.
    tables: HeldTables,
    /// The links `hyperlink` ops added.
    links: HeldLinks,
    /// The notes `note` ops added.
    notes: HeldNotes,
}

/// An [`AddedSheet`] when the session saves it.
pub(super) struct Finished {
    /// The first and last row written, a row with only a height included;
    /// `None` when the sheet has no row.
    pub(super) rows: Option<(u32, u32)>,
    /// The name of the sheet, as a table of `tables` finds its part.
    pub(super) name: String,
    /// The worksheet, to give it the relationships of its tables.
    pub(super) shared: Shared,
    /// The tables to add to the sheet, in the order of their ops.
    pub(super) tables: Vec<PlacedTable>,
    /// The links to add to the sheet, in the order they are written.
    pub(super) links: Vec<PlacedLink>,
    /// The notes to add to the sheet, in the order of their ops.
    pub(super) notes: Vec<Note>,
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
            tables: HeldTables::default(),
            links: HeldLinks::default(),
            notes: HeldNotes::default(),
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
            tables: self.tables.count(),
            table_columns: self.tables.column_count(),
            links: self.links.count(),
            notes: self.notes.count(),
            held_text: self.links.bytes() + self.notes.bytes(),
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

    /// Holds `link`, in place of the one an earlier op gave the same range.
    /// `totals` counts the links of the session's sheets and the bytes they
    /// take.
    ///
    /// # Errors
    ///
    /// The refusals of [`Totals::add_link`].
    fn hyperlink(&mut self, run: &Run<'_>, link: Link, totals: &mut Totals) -> Result<(), Stop> {
        // The session adds every link of the sheet, so what it holds in all says
        // enough.
        let sheet = LinkedSheet::default();
        let replaced = self.links.bytes_at(link.range);
        totals.add_link(link.bytes, replaced, &sheet, run)?;
        self.links.hold(run.line, link);
        Ok(())
    }

    /// Applies the op `op`. `lookups` gives the cell format of a style name;
    /// `totals` counts what the session's sheets hold in all.
    ///
    /// # Errors
    ///
    /// The `Stop` of the op, as [`rows`](Self::rows), [`cell`](Self::cell),
    /// [`merge`](Self::merge), [`column_width`](Self::column_width),
    /// [`add_table`](Self::add_table), [`hyperlink`](Self::hyperlink) and
    /// [`HeldNotes::hold`] say.
    pub(in super::super) fn apply(
        &mut self,
        run: &mut Run<'_>,
        op: AddedOp,
        lookups: &Lookups<'_>,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        match op {
            AddedOp::Rows(line) => self.rows(run, &line, lookups, totals),
            AddedOp::Cell(cell) => self.cell(run, cell.at, &cell.tagged, lookups, totals),
            AddedOp::Merge(range) => self.merge(run, range, totals),
            AddedOp::ColumnWidth(first, last, width) => {
                self.column_width(run, (first, last, width), totals)
            }
            AddedOp::Freeze(panes) => {
                self.layout.freeze(panes);
                Ok(())
            }
            AddedOp::AutoFilter(range) => {
                self.layout.auto_filter(range, run.line);
                Ok(())
            }
            AddedOp::AddTable(table) => self.add_table(run, table, totals),
            AddedOp::Hyperlink(link) => self.hyperlink(run, link, totals),
            AddedOp::Note(note) => self.notes.hold(run, note, totals),
            AddedOp::Protect(protection) => {
                self.layout.protect(protection);
                Ok(())
            }
        }
    }

    /// Finishes the sheet when the session saves: the open row is pushed and
    /// the rows and the layout go into the worksheet, and each table is given
    /// its range, which ends at the last row written when its op gave no
    /// `lastRow`.
    ///
    /// # Errors
    ///
    /// The `Stop` of the writer failing, `merge_overlap` at the line of
    /// the op whose range overlaps one before it, and the refusals of a table
    /// that shares a cell with something else (`tables/overlaps.rs`); then
    /// `hyperlink_overlap` of two links that share a cell.
    pub(super) fn finish(mut self) -> Result<Finished, Stop> {
        let mut rows = None;
        if let Some(stream) = self.stream.take() {
            let spooled = stream.finish().map_err(Stop::from)?;
            rows = spooled.rows();
            self.shared.borrow_mut().rows = Some(spooled);
        }
        let tables = self.tables.placed(rows.map_or(0, |(_, last)| last));
        self.layout.apply(&mut self.shared.borrow_mut(), &tables)?;
        Ok(Finished {
            rows,
            name: self.name,
            shared: self.shared,
            tables,
            links: self.links.placed(&[])?,
            notes: self.notes.given(),
        })
    }
}

#[cfg(test)]
mod tests;
