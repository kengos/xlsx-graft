//! [`followed`]: which tables a sheet of the workbook had cover the rows
//! `appendRows` ops added, as changes to their parts. A table that does not meet
//! every condition is left as it is and nothing is refused: Excel repairs a
//! workbook in which a table shares a cell with another table or a merged range,
//! or holds an array formula, and the caller did not ask for the range.

use super::WrittenCells;
use xlsx_graft_cell::CellRef;
use xlsx_graft_write::sheet::{CellRange, grown_overlaps};
use xlsx_graft_write::table::{ExistingTable, TableChange, TableEdit};

/// The changes to the parts of `tables`, the tables the sheet had, that the
/// cells `written` by its `appendRows` ops make, in the order of `tables`.
/// `others` gives the ranges a table may not share a cell with: the tables the
/// session adds, the merged ranges and the filter of the sheet. It is called only
/// when a table would follow but for them.
///
/// A table follows to the last row with a cell when all of this holds:
/// - the first row with a cell is below its header (in its `ref`, for a table
///   with no header row) and no lower than the row under its `ref`, and the last
///   one is below its `ref`;
/// - it has no totals row, and its data is the cells of the sheet;
/// - a cell was written in one of its columns, and no array formula covers one;
/// - its new range shares no cell with another of `tables` or with `others`;
/// - its part can be given another range.
///
/// A table that does not follow, and one whose rows were written within its
/// `ref`, loses its `insertRow` when a cell was written in its columns between
/// the first and the last row of its `ref`. Which row a cell of a column is in is
/// not known: with several rows appended to a table that does not follow, that
/// one of them reaches it and that one has a cell in its columns is enough. A part
/// that cannot be given another range is left as it is.
pub(in super::super) fn followed(
    tables: &[ExistingTable],
    written: &WrittenCells,
    others: impl FnOnce() -> Vec<CellRange>,
) -> Vec<TableEdit> {
    let (_, last) = written.rows;
    let mut follows: Vec<bool> = (tables.iter())
        .map(|table| reaches(table, written))
        .collect();
    if follows.contains(&true) {
        let ranges: Vec<CellRange> = tables.iter().map(|table| table.range).collect();
        let overlaps = grown_overlaps(&ranges, last, &others());
        for (follows, overlaps) in follows.iter_mut().zip(overlaps) {
            *follows &= !overlaps;
        }
    }
    let changes = tables.iter().zip(follows).filter_map(|(table, follows)| {
        let range = follows.then(|| to_row(table.range, last)).flatten();
        let change = match range {
            Some(range) => TableChange::Extend { range },
            None if fills(table, written) => TableChange::FillInsertRow,
            None => return None,
        };
        let part = table.part.clone();
        Some(TableEdit { part, change })
    });
    changes.collect()
}

/// Whether `table` follows the cells `written`, if nothing is in the way.
fn reaches(table: &ExistingTable, written: &WrittenCells) -> bool {
    let (first, last) = written.rows;
    let (top, bottom) = (table.range.first().row(), table.range.last().row());
    let columns = (table.range.first().column(), table.range.last().column());
    first >= top.saturating_add(table.header_rows)
        && first <= bottom.saturating_add(1)
        && last > bottom
        && !table.has_totals
        && table.of_cells
        && table.extendable
        && written.columns.meets(columns.0, columns.1)
        && !written.arrays.meets(columns.0, columns.1)
}

/// Whether a cell of `written` may be in the rows of the `ref` of `table`, in its
/// columns, for a table that shows an empty row and keeps its `ref`.
fn fills(table: &ExistingTable, written: &WrittenCells) -> bool {
    let (first, last) = written.rows;
    let range = table.range;
    table.insert_row
        && table.extendable
        && first <= range.last().row()
        && last >= range.first().row()
        && (written.columns).meets(range.first().column(), range.last().column())
}

/// `range` with `row` as its last row.
fn to_row(range: CellRange, row: u32) -> Option<CellRange> {
    let last = CellRef::new(range.last().column(), row)?;
    Some(CellRange::new(range.first(), last))
}

#[cfg(test)]
mod tests;
