//! [`Finished`]: an [`ExistingSheet`] as the session saves it, with what the
//! ops held until then given to its edit.

use super::rows::RowsWritten;
use super::{ExistingSheet, ValueOps};
use crate::write::report::RowsOp;
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use crate::write::tables::{PlacedTable, RowCells, TableRange, Taken};
use crate::write::tables::{apart, follow, off_filters, off_merges};
use std::collections::HashMap;
use std::io::{Read, Seek};
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::{CellRange, SheetEdit};
use xlsx_graft_write::table::TableChange;

impl ExistingSheet<'_> {
    /// The edit with the cell formats resolved, the rows of `appendRows` and
    /// `replaceRows` given to it, the ranges held merged and the auto filter
    /// set, when the session saves: the part, the last op that wrote a value
    /// to each cell, the ranges the `merge` ops with `clearValues` cleared, the
    /// rows written, the tables to add and the changes to the tables the
    /// worksheet has come with it. The rows are given first, because a table
    /// without a `lastRow` ends at the last of them, then the table that gets
    /// the rows of `replaceRows` has its range, which the ranges merged and the
    /// filter are compared with, and the tables that follow the rows of
    /// `appendRows` are looked for last, among all the ranges the sheet then
    /// holds.
    ///
    /// # Errors
    ///
    /// See [`PendingFormats::resolve`], [`SheetRows::finish`], [`apart`],
    /// [`ReplacedTable::place`], [`HeldMerges::merge_into`], [`off_merges`],
    /// [`HeldFilter::set_in`] and [`off_filters`], in this order.
    pub(in super::super) fn finish<R: Read + Seek>(
        self,
        styles: &mut Styles,
        open: &mut Open<'_, R>,
    ) -> Result<Finished, Stop> {
        let mut edit = self.edit;
        self.formats.resolve(&mut edit, styles, open)?;
        let replaced = self.rows.table.clone();
        let rows = self.rows.finish(&mut edit, &self.maker)?;
        let tables = self.tables.placed(edit.last_row());
        let mut given: Vec<TableRange> = tables.iter().map(TableRange::from).collect();
        apart(edit.tables().iter().map(|found| found.table), &given)?;
        let mut changes = Vec::new();
        if let Some((table, rows)) = replaced.zip(rows.as_ref()) {
            let (range, change) = table.place(&mut edit, rows, open)?;
            given.push(range);
            changes.push(change);
        }
        // The lines are for the refusal of a merged range that overlaps a table
        // added.
        let lines = if tables.is_empty() {
            HashMap::new()
        } else {
            self.merges.lines(&self.clears)
        };
        let mut edit = self.merges.merge_into(edit)?;
        let taken = |range: CellRange| Taken {
            range,
            line: lines.get(&range).copied(),
        };
        off_merges(edit.merged_ranges().map(taken), &given)?;
        let line = self.filter.line();
        self.filter.set_in(&mut edit)?;
        let filters = edit.auto_filter_ranges().iter();
        let filters = filters.map(|&range| Taken { range, line });
        off_filters(filters, &given)?;
        if let Some(cells) = appended(rows.as_ref()) {
            changes = follow(edit.tables(), cells, || {
                let added = given.iter().map(|table| table.range);
                let filters = edit.auto_filter_ranges().iter().copied();
                added.chain(edit.merged_ranges()).chain(filters).collect()
            });
        }
        Ok(Finished {
            edit,
            part: self.part,
            lines: self.lines,
            clears: self.clears,
            rows,
            tables,
            changes,
        })
    }
}

/// An [`ExistingSheet`] when the session saves it.
pub(in super::super) struct Finished {
    pub(in super::super) edit: SheetEdit,
    /// The worksheet part of the edit.
    pub(in super::super) part: PartName,
    /// The last op that wrote a value to each cell.
    pub(in super::super) lines: ValueOps,
    /// The ranges the `merge` ops with `clearValues` cleared, each with the
    /// line of its op.
    pub(in super::super) clears: Vec<(CellRange, u64)>,
    /// The op and the rows that `appendRows` or `replaceRows` ops wrote; `None`
    /// when neither op named the sheet.
    pub(in super::super) rows: Option<RowsWritten>,
    /// The tables to add.
    pub(in super::super) tables: Vec<PlacedTable>,
    /// The parts of the tables of the worksheet that the rows written change.
    pub(in super::super) changes: Vec<(PartName, TableChange)>,
}

/// Where the cells `appendRows` wrote are; `None` when it wrote none.
fn appended(rows: Option<&RowsWritten>) -> Option<&RowCells> {
    let appended = rows.filter(|rows| rows.op == RowsOp::AppendRows);
    appended.and_then(|rows| rows.cells.as_ref())
}
