//! The messages of the refusals that give row numbers, one function for each
//! reason.

use crate::RowArgs;

pub(super) fn cell_behind(rows: RowArgs) -> String {
    let RowArgs {
        last_row,
        last_column,
        ..
    } = rows;
    if last_column.0.is_some() {
        return format!(
            "the cell is not after the last cell written, which is in column {last_column} of row {last_row}"
        );
    }
    format!("the cell is not after the rows written; the last row written is row {last_row}")
}

pub(super) fn out_of_order(rows: RowArgs) -> String {
    let RowArgs { row, last_row, .. } = rows;
    format!(
        "row {row} is not after row {last_row}, the last row written or, for the first row of `appendRows`, the last row of the sheet"
    )
}

pub(super) fn in_appended(rows: RowArgs) -> String {
    let RowArgs { row, first_row, .. } = rows;
    format!(
        "row {row} is not above row {first_row}, the first row `appendRows` wrote, so the op cannot change it"
    )
}
