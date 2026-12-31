//! What becomes of the one table of a sheet whose rows a `replaceRows` op
//! replaces: [`replaceable`] says whether it can keep its columns, and
//! [`replaced`] gives its range and the order of its columns from the rows
//! written. The names of the columns must all be in the header row, in any order:
//! a formula that names a column that is gone would break, and a column more
//! cannot be told from a cell beside the table.

use super::WrittenCells;
use std::collections::HashMap;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::table::{ExistingTable, TableChange, TableEdit};

/// The table of `tables`, those of a sheet, that can take other rows: the only
/// one of the sheet, with one header row and no totals row, whose data is the
/// cells of the sheet and whose part gives the names of its columns.
pub(in super::super) fn replaceable(tables: &[ExistingTable]) -> Option<&ExistingTable> {
    let [table] = tables else {
        return None;
    };
    let whole =
        table.header_rows == 1 && !table.has_totals && table.of_cells && table.columns.is_some();
    whole.then_some(table)
}

/// The refusal of the rows for a table, and the range it is about.
pub(in super::super) type Refusal = (OpRefusal, CellRange);

/// The new range of `table`, which is [`replaceable`], and the change to its part,
/// when `header` are the texts of the cells of its columns in its header row
/// (`None` for a cell that is no string) and `written` are the cells of the rows.
/// The range ends at the last row with a cell, or one row below the header.
///
/// # Errors
///
/// In this order:
/// - `table_header`, with the range the table had, when `header` is not each name
///   of its columns once, or no row is below the header;
/// - `table_array`, with the new range, when an array formula covers one of its
///   columns, in any row.
pub(in super::super) fn replaced(
    table: &ExistingTable,
    header: &[Option<String>],
    written: Option<&WrittenCells>,
) -> Result<(CellRange, TableEdit), Refusal> {
    let not_the_header = (OpRefusal::TableHeader, table.range);
    let names = table.columns.as_deref().unwrap_or_default();
    let order = order_of(names, header).ok_or(not_the_header)?;
    let (first, last) = (table.range.first(), table.range.last());
    let last_written = written.map_or(0, |written| written.rows.1);
    let row = last_written.max(first.row().saturating_add(1));
    let last = CellRef::new(last.column(), row).ok_or(not_the_header)?;
    let range = CellRange::new(first, last);
    let arrays = written.map(|written| &written.arrays);
    if arrays.is_some_and(|arrays| arrays.meets(first.column(), last.column())) {
        return Err((OpRefusal::TableArray, range));
    }
    let change = TableChange::Replace { range, order };
    let part = table.part.clone();
    Ok((range, TableEdit { part, change }))
}

/// For each text of `header`, the position in `names` of that name; `None` when
/// `header` is not each of `names` once.
fn order_of(names: &[String], header: &[Option<String>]) -> Option<Vec<usize>> {
    let mut positions: HashMap<&str, usize> = (names.iter().map(String::as_str)).zip(0..).collect();
    let order: Option<Vec<usize>> = (header.iter())
        .map(|text| positions.remove(text.as_deref()?))
        .collect();
    order.filter(|order| order.len() == names.len())
}

#[cfg(test)]
mod tests;
