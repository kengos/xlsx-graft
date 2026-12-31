//! The tables the `addTable` ops add to a sheet: [`HeldTables`] holds them
//! until the session saves, since the range of one may end at the last row of
//! the sheet, and says which cells are the header of one; [`PlacedTable`] is a
//! table with its range. `tables/overlaps.rs` refuses a table that shares a
//! cell with another table, a merged range or the filter of the sheet, once
//! the ranges are known. [`WrittenCells`] is what the rows written to a sheet say
//! to the tables the workbook had: `tables/follow.rs` says which of them cover the
//! rows appended, and `tables/replaced.rs` what becomes of the one table of a sheet
//! whose rows are replaced; `tables/changed.rs` holds the parts changed already.

mod changed;
mod follow;
mod overlaps;
mod replaced;

use super::content_op::TableOp;
use std::collections::BTreeMap;
use xlsx_graft_cell::CellRef;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::NewTable;
use xlsx_graft_write::{ColumnSet, SpooledRows};

pub(super) use changed::ChangedTables;
pub(super) use follow::followed;
pub(super) use overlaps::Around;
pub(super) use replaced::{replaceable, replaced};

/// The tables the ops added to a sheet, in the order of the ops.
#[derive(Default)]
pub(super) struct HeldTables {
    /// Each with the line of its op.
    tables: Vec<(u64, TableOp)>,
    /// The ranges of the headers by row, then first column, so that a `cell`
    /// op looks at those of its row alone.
    headers: BTreeMap<(u32, u16), CellRange>,
}

/// A table with its range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlacedTable {
    /// The line of its op.
    pub(super) line: u64,
    pub(super) table: NewTable,
}

/// Where the cells of the rows written to a sheet are.
pub(super) struct WrittenCells {
    /// The first and the last row with a cell, one with a format alone included.
    pub(super) rows: (u32, u32),
    /// The columns with a cell.
    pub(super) columns: ColumnSet,
    /// The columns that the range of an array formula, or the cell of a formula
    /// that spills, is in.
    pub(super) arrays: ColumnSet,
}

impl WrittenCells {
    /// The cells of `rows`; `None` when no row has one.
    pub(super) fn of(rows: &SpooledRows) -> Option<Self> {
        let (first, last) = rows.cells()?;
        Some(Self {
            rows: (first.row(), last.row()),
            columns: rows.cell_columns().clone(),
            arrays: rows.array_columns().clone(),
        })
    }
}

impl HeldTables {
    /// Holds the table of the op on line `line`.
    pub(super) fn hold(&mut self, line: u64, table: TableOp) {
        let key = (table.at.row(), table.at.column());
        self.headers.insert(key, table.header());
        self.tables.push((line, table));
    }

    /// How many tables are held.
    pub(super) fn count(&self) -> usize {
        self.tables.len()
    }

    /// How many columns the tables held have in all.
    pub(super) fn column_count(&self) -> usize {
        let columns = self.tables.iter().map(|(_, table)| table.columns.len());
        columns.sum()
    }

    /// The range of the header that holds the cell `at`.
    pub(super) fn header_at(&self, at: CellRef) -> Option<CellRange> {
        self.headers_in(CellRange::new(at, at)).next()
    }

    /// The range of the first header, from the top row down, that a `merge` of
    /// `range` with `clearValues` clears a cell of: any cell but the top-left
    /// one of `range`, whose value the merge keeps.
    pub(super) fn header_cleared(&self, range: CellRange) -> Option<CellRange> {
        let kept = range.first();
        self.headers_in(range).find(|header| {
            let last = header.last().column().min(range.last().column());
            header.first().row() != kept.row() || last != kept.column()
        })
    }

    /// The ranges of the headers that share a cell with `range`, from the top
    /// row down.
    fn headers_in(&self, range: CellRange) -> impl Iterator<Item = CellRange> {
        let rows = (range.first().row(), 0)..=(range.last().row(), u16::MAX);
        let headers = self.headers.range(rows).map(|(_, header)| *header);
        headers.filter(move |header| header.overlaps(range))
    }

    /// The tables with their ranges, in the order of their ops, on a sheet
    /// whose last row is `sheet_last`.
    pub(super) fn placed(self, sheet_last: u32) -> Vec<PlacedTable> {
        let tables = self.tables.into_iter();
        tables
            .map(|(line, op)| PlacedTable {
                line,
                table: NewTable {
                    range: op.range(sheet_last),
                    name: op.name,
                    columns: op.columns,
                    style: op.style,
                    filter_buttons: op.filter_buttons,
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
