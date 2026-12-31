//! The tables of the `addTable` ops from the op to the save: [`HeldTables`],
//! those of one sheet, whose ranges are known when the session saves
//! ([`PlacedTable`]), and [`TableToAdd`], a table with the sheet its part is
//! added for. The ranges are kept off the other ranges of the sheet by
//! `overlap.rs`. The tables the workbook had that follow the rows appended to
//! their sheet are in `follow.rs`, and what a table is after the rows of its
//! sheet are replaced in `replaced.rs`.
//!
//! - An `addTable` op writes the names of its `columns` to the header cells
//!   from `at` to the right, because Excel repairs a table whose header cell
//!   holds another text than the name of its column. On a sheet the session
//!   added the header is written as `cell` ops write cells (`added/cells.rs`),
//!   and on a worksheet the workbook had as values that keep the formats of
//!   their cells (`existing/table.rs`).
//! - Its range ends at `lastRow`, which a later op does not change, or, when
//!   `lastRow` is left out, at the last row the sheet has when the session
//!   saves, and never above the row after the header. The last row of a sheet
//!   the session added is the `lastRow` of the sheet in the result: rows with
//!   a height and no cell count, rows with neither do not. The last row of a
//!   worksheet the workbook had is the one `appendRows` writes after
//!   (`existing/rows.rs`), with the rows appended.
//! - The range is compared, when the session saves, with those of the tables
//!   of the sheet, then with its merged ranges, then with its auto filter; the
//!   first overlap is the one reported. The range of an array formula and a
//!   pivot table are not compared with it.
//! - The sheets of a session hold at most 1,024 tables added
//!   (`tables_too_many`) with at most 16,384 columns in all
//!   (`table_columns_too_many`), because the session keeps the names of the
//!   columns until it saves; those of a sheet that is deleted are no longer
//!   counted, and its tables and their names are gone with it.

mod follow;
mod overlap;
mod replaced;

use super::added::Shared;
use super::content_op::AddTable;
use xlsx_graft_cell::CellRef;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::NewTable;

pub(super) use follow::{RowCells, follow};
pub(super) use overlap::{TableRange, Taken, apart, off_filters, off_merges};
pub(super) use replaced::{column_order, replaced_range};

/// The tables added to one sheet, each with the line of its op, in the order
/// of the ops.
#[derive(Default)]
pub(super) struct HeldTables(Vec<(AddTable, u64)>);

/// A table whose range is known.
#[derive(Debug)]
pub(super) struct PlacedTable {
    /// The line of its `addTable` op.
    pub(super) line: u64,
    pub(super) table: NewTable,
}

/// The sheet a table is added to.
pub(super) enum Home {
    /// A sheet the session added: its name in the workbook written, and its
    /// worksheet.
    Added { name: String, sheet: Shared },
    /// A worksheet the workbook had: its part, and the position of its edit
    /// among the edits of the save.
    Existing { part: PartName, edit: usize },
}

/// A table to add when the workbook is written.
pub(super) struct TableToAdd {
    pub(super) placed: PlacedTable,
    pub(super) home: Home,
}

impl HeldTables {
    /// Holds `table`, which the op on line `line` adds.
    pub(super) fn hold(&mut self, table: AddTable, line: u64) {
        self.0.push((table, line));
    }

    /// How many tables are held.
    pub(super) fn count(&self) -> usize {
        self.0.len()
    }

    /// How many columns the tables held have in all.
    pub(super) fn columns(&self) -> usize {
        self.0.iter().map(|(table, _)| table.columns.len()).sum()
    }

    /// The tables with their ranges, on a sheet whose last row is `last_row`
    /// (0 for a sheet with no row).
    pub(super) fn placed(self, last_row: u32) -> Vec<PlacedTable> {
        let place = |(table, line): (AddTable, u64)| PlacedTable {
            line,
            table: NewTable {
                range: range_of(&table, last_row),
                name: table.name,
                columns: table.columns,
                style: table.style,
                filter_buttons: table.filter_buttons,
            },
        };
        self.0.into_iter().map(place).collect()
    }
}

/// The range of `table` on a sheet whose last row is `last_row`.
fn range_of(table: &AddTable, last_row: u32) -> CellRange {
    let header = table.header();
    let first = table.at.row().saturating_add(1);
    let last = table.last_row.unwrap_or(last_row).max(first);
    let corner = CellRef::new(header.last().column(), last);
    CellRange::new(table.at, corner.unwrap_or(header.last()))
}

#[cfg(test)]
mod tests;
