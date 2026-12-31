//! [`grown_overlaps`]: which of the tables of a sheet share a cell with something
//! else once they end at a later row.

use super::super::CellRange;
use super::columns_tree::ColumnsTree;

/// For each of `tables`, whether it would share a cell with another of `tables`
/// or with a range of `others` if its last row were `last_row` and the others
/// stayed as they are. A range that starts at or above `last_row` and ends at or
/// below the first row of the table does, when they have a column in common.
///
/// It takes O((n + k) log 16,384) for the n `tables` and the k `others`: a
/// [`ColumnsTree`] holds for each column the greatest last row of the ranges
/// written to it, and each table is looked up before it is written, once from
/// the first table on and once from the last back, so that it is not compared
/// with itself.
#[must_use]
pub fn grown_overlaps(tables: &[CellRange], last_row: u32, others: &[CellRange]) -> Vec<bool> {
    let mut tree = ColumnsTree::new();
    for other in others {
        write(&mut tree, *other, last_row);
    }
    let mut found = vec![false; tables.len()];
    for (found, table) in found.iter_mut().zip(tables) {
        *found = meets(&tree, *table);
        write(&mut tree, *table, last_row);
    }
    let mut tree = ColumnsTree::new();
    for (found, table) in found.iter_mut().zip(tables).rev() {
        *found |= meets(&tree, *table);
        write(&mut tree, *table, last_row);
    }
    found
}

/// The first and last column of `range`.
fn columns(range: CellRange) -> (u16, u16) {
    (range.first().column(), range.last().column())
}

/// Writes the last row of `range` to its columns, unless it starts below
/// `last_row`.
fn write(tree: &mut ColumnsTree, range: CellRange, last_row: u32) {
    if range.first().row() <= last_row {
        tree.raise(columns(range), (range.last().row(), 0));
    }
}

/// Whether a range written to `tree` ends at or below the first row of `table`,
/// in one of its columns.
fn meets(tree: &ColumnsTree, table: CellRange) -> bool {
    let bottom = tree.max(columns(table)).map(|(row, _)| row);
    bottom.is_some_and(|row| row >= table.first().row())
}
