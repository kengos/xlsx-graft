//! What the rows of `appendRows` and `replaceRows` ops do to the tables the sheet
//! had, when the session saves: the inputs of the decisions of
//! `tables/follow.rs` and `tables/replaced.rs`, and the refusal of a table that
//! cannot keep its columns.

use super::rows::RowsWritten;
use crate::write::report::RowsOp;
use crate::write::stop::Stop;
use crate::write::tables::{PlacedTable, followed, replaceable, replaced};
use xlsx_graft_write::sheet::{CellRange, SheetEdit};
use xlsx_graft_write::table::TableEdit;

/// The changes to the parts of the tables that cover the rows `rows` appended to
/// the sheet of `edit`, to which the tables `added` are added. None when the
/// worksheet keeps a filter, a merged range or a row where the edit does not see
/// it: what a table would grow over is not known.
pub(super) fn following(
    edit: &SheetEdit,
    rows: Option<&RowsWritten>,
    added: &[PlacedTable],
) -> Vec<TableEdit> {
    let appended = rows.filter(|rows| rows.op == RowsOp::AppendRows);
    let cells = appended.and_then(|rows| rows.cells.as_ref());
    let cells = cells.filter(|_| edit.table_neighbors_known());
    let others = || {
        let added = added.iter().map(|placed| placed.table.range);
        let ranges = added.chain(edit.filter_range());
        ranges.chain(edit.merged_ranges()).collect()
    };
    cells.map_or_else(Vec::new, |cells| followed(edit.tables(), cells, others))
}

/// The table of a sheet whose rows were replaced.
pub(super) struct ReplacedTable {
    /// Its new range.
    pub(super) range: CellRange,
    /// The line of the first `replaceRows` op.
    pub(super) line: u64,
    /// The change to its part.
    pub(super) table_edit: TableEdit,
}

/// The table of the sheet of `edit` whose rows `rows` replaced, which `edit` is
/// given the new range of; `None` when they were not replaced or the sheet has
/// no table with a header row (one that cannot take other rows was refused when
/// the op was applied).
///
/// # Errors
///
/// Those of [`replaced`], at the line of the first `replaceRows` op.
pub(super) fn replace_table(
    edit: &mut SheetEdit,
    rows: Option<&RowsWritten>,
) -> Result<Option<ReplacedTable>, Stop> {
    let rows = rows.filter(|rows| rows.op == RowsOp::ReplaceRows);
    let Some((rows, table)) = rows.zip(replaceable(edit.tables())) else {
        return Ok(None);
    };
    let line = rows.line;
    let (range, table_edit) =
        replaced(table, &rows.header, rows.cells.as_ref()).map_err(|(reason, range)| {
            Stop::refused(line, "replaceRows", "", reason, &range.to_string())
        })?;
    // The table is the only one of the sheet.
    edit.set_table_range(0, range);
    Ok(Some(ReplacedTable {
        range,
        line,
        table_edit,
    }))
}
