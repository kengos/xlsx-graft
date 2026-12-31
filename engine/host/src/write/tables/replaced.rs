//! What a table is after the rows of its sheet are replaced: the order of its
//! columns ([`column_order`]) and its range ([`replaced_range`]).

use std::collections::HashMap;
use xlsx_graft_cell::CellRef;
use xlsx_graft_write::sheet::CellRange;

/// For each cell of the new header row `names`, from the left, the position
/// in `columns`, the names of the columns of the table, of the one it holds.
/// `None` unless the cells hold each name once, as a string that is the same
/// character for character.
pub(in crate::write) fn column_order(
    columns: &[String],
    names: &[Option<String>],
) -> Option<Vec<usize>> {
    let mut positions: HashMap<&str, usize> = HashMap::with_capacity(columns.len());
    for (position, name) in columns.iter().enumerate() {
        positions.insert(name, position);
    }
    // A name two columns have is there once, so the second cell that holds it
    // finds none.
    let order = names.iter().map(|name| positions.remove(name.as_deref()?));
    let order: Vec<usize> = order.collect::<Option<_>>()?;
    (order.len() == columns.len()).then_some(order)
}

/// The range of a table whose header row is `header` when the last of the new
/// rows that has a cell is `last`: from the header to that row, or to the row
/// after the header when that is lower, or the header alone in the last row of
/// a sheet.
pub(in crate::write) fn replaced_range(header: CellRange, last: u32) -> CellRange {
    let row = last.max(header.last().row().saturating_add(1));
    let end = CellRef::new(header.last().column(), row);
    CellRange::new(header.first(), end.unwrap_or(header.last()))
}

#[cfg(test)]
mod tests;
