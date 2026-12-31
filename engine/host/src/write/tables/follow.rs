//! [`follow`]: the tables of a worksheet the workbook had after `appendRows`
//! ops: those whose range now ends at the last row appended, and those that are
//! no longer empty.
//!
//! Excel repairs a workbook in which a table shares a cell with another table,
//! a merged range, the auto filter of the sheet or an array formula. The caller
//! did not give the range of a table that follows, so none is refused: a table
//! whose range would then share a cell with one of them keeps its range.

use xlsx_graft_cell::CellRef;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::{CellRange, SheetTable, overlap_indices, overlapping};
use xlsx_graft_write::table::TableChange;
use xlsx_graft_write::{ColumnSet, SpooledRows};

/// Where the cells of the rows an op wrote are.
#[derive(Debug, Clone)]
pub(in crate::write) struct RowCells {
    /// The first and the last row with a cell, one that holds a format alone
    /// included.
    pub(in crate::write) rows: (u32, u32),
    /// The columns with a cell.
    pub(in crate::write) columns: ColumnSet,
    /// The columns of the ranges of the array formulas.
    pub(in crate::write) arrays: ColumnSet,
}

impl RowCells {
    /// Where the cells of `rows` are; `None` when they have none.
    pub(in crate::write) fn of(rows: &SpooledRows) -> Option<Self> {
        let (first, last) = rows.cells()?;
        Some(Self {
            rows: (first.row(), last.row()),
            columns: rows.cell_columns().clone(),
            arrays: rows.array_columns().clone(),
        })
    }
}

/// The parts of the tables `tables` that the rows `rows`, appended to their
/// sheet, change, each with its change. `taken` gives the ranges of the sheet
/// that a table cannot hold and that are not of `tables`: the tables added,
/// the merged ranges and the auto filter. It is not called when no table
/// would follow.
///
/// A table follows the rows when its range can be changed
/// ([`SheetTable::resizable`]), the first row is below its header (not above its
/// first row, for a table with no header) and no lower than right below it, the
/// last row is below it, one of its columns has a cell and none is in the range
/// of an array formula, and the range it would have shares no cell with
/// another table or a range of `taken`. When two of `tables` share a cell, none
/// follows.
pub(in crate::write) fn follow(
    tables: &[SheetTable],
    rows: &RowCells,
    taken: impl FnOnce() -> Vec<CellRange>,
) -> Vec<(PartName, TableChange)> {
    let grown: Vec<Option<CellRange>> = tables.iter().map(|table| grown(table, rows)).collect();
    let free = free(tables, &grown, taken);
    let changes = tables.iter().zip(grown.into_iter().zip(free));
    let changes = changes.filter_map(|(table, (range, free))| {
        let change = match range.filter(|_| free) {
            Some(range) => TableChange::Range(range),
            None => (table.insert_row && filled(table, rows)).then_some(TableChange::InsertRow)?,
        };
        Some((table.part.clone(), change))
    });
    changes.collect()
}

/// The range of `table` down to the last of `rows`, when the table and the rows
/// are such that it follows them, whatever else the sheet holds.
fn grown(table: &SheetTable, rows: &RowCells) -> Option<CellRange> {
    let (first, last) = (table.table.first(), table.table.last());
    let below_header = match table.header {
        Some(header) => rows.rows.0 > header.last().row(),
        None => rows.rows.0 >= first.row(),
    };
    let next = rows.rows.0 <= last.row().saturating_add(1);
    let columns = (first.column(), last.column());
    let follows = table.resizable
        && below_header
        && next
        && rows.rows.1 > last.row()
        && rows.columns.any_in(columns.0, columns.1)
        && !rows.arrays.any_in(columns.0, columns.1);
    let end = CellRef::new(last.column(), rows.rows.1).filter(|_| follows)?;
    Some(CellRange::new(first, end))
}

/// Whether each table of `tables` whose range would be that of `grown` shares no
/// cell with another table or with the ranges `taken`.
fn free(
    tables: &[SheetTable],
    grown: &[Option<CellRange>],
    taken: impl FnOnce() -> Vec<CellRange>,
) -> Vec<bool> {
    let held: Vec<CellRange> = tables.iter().map(|table| table.table).collect();
    if grown.iter().all(Option::is_none) || overlap_indices(&[], &held).is_some() {
        return vec![false; tables.len()];
    }
    // No two of the tables share a cell, so a table that would grow can only
    // meet another one in the rows it takes.
    let ranges = grown.iter().zip(&held);
    let (whole, added): (Vec<CellRange>, Vec<CellRange>) = ranges
        .map(|(grown, held)| grown.map_or((*held, *held), |grown| (grown, below(*held, grown))))
        .unzip();
    let (others, tables) = (overlapping(&taken(), &whole), overlapping(&held, &added));
    let met = others.into_iter().zip(tables);
    met.map(|(other, table)| !other && !table).collect()
}

/// The rows of `grown` that `held`, the same range with fewer rows, does not
/// have.
fn below(held: CellRange, grown: CellRange) -> CellRange {
    let first = CellRef::new(held.first().column(), held.last().row().saturating_add(1));
    CellRange::new(first.unwrap_or(grown.last()), grown.last())
}

/// Whether `rows` has a cell in a column of `table` and a row in its range. The
/// two are not looked for in the same row, so a table that has them in different
/// rows is no longer marked as empty while the row in its range has no cell in
/// its columns.
fn filled(table: &SheetTable, rows: &RowCells) -> bool {
    let (first, last) = (table.table.first(), table.table.last());
    rows.rows.0 <= last.row()
        && rows.rows.1 >= first.row()
        && rows.columns.any_in(first.column(), last.column())
}

#[cfg(test)]
mod tests;
