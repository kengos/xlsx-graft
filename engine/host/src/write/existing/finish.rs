//! [`ExistingSheet::finish`]: what an existing sheet gives the save, once its
//! cell formats are resolved, its rows given to the edit, its ranges merged,
//! and the tables added given their ranges and compared with what the sheet
//! holds.

use super::rows::RowsWritten;
use super::{ExistingSheet, Writer};
use crate::write::report::RowsOp;
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use crate::write::tables::{Around, PlacedTable, followed};
use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::{CellRange, SheetEdit};
use xlsx_graft_write::table::TableEdit;

/// An [`ExistingSheet`] when the session saves it.
pub(in super::super) struct Finished {
    pub(in super::super) edit: SheetEdit,
    /// The worksheet part of the edit.
    pub(in super::super) part: PartName,
    /// The last op that wrote a value to each cell.
    pub(in super::super) writers: BTreeMap<CellRef, Writer>,
    /// The ranges the `merge` ops with `clearValues` cleared, each with the
    /// line of its op.
    pub(in super::super) clears: Vec<(CellRange, u64)>,
    /// The op and the rows that `appendRows` or `replaceRows` ops wrote; `None`
    /// when neither op named the sheet.
    pub(in super::super) rows: Option<RowsWritten>,
    /// The tables to add to the sheet, in the order of their ops.
    pub(in super::super) tables: Vec<PlacedTable>,
    /// The changes to the parts of the tables the sheet had.
    pub(in super::super) table_edits: Vec<TableEdit>,
}

impl ExistingSheet<'_> {
    /// The edit with the cell formats resolved, the rows of `appendRows` and
    /// `replaceRows` given to it and the ranges held merged, when the session
    /// saves: the part, the last op that wrote a value to each
    /// cell, the ranges the `merge` ops with `clearValues` cleared, the
    /// rows written and the tables to add come with it. A table whose op gave
    /// no `lastRow` ends at the last row of the sheet, the rows appended
    /// included. The tables the sheet had that cover the rows appended are given
    /// their new range.
    ///
    /// # Errors
    ///
    /// See [`PendingFormats::resolve`](super::formats::PendingFormats::resolve),
    /// [`SheetRows::finish`](super::rows::SheetRows::finish),
    /// [`HeldMerges::merge_into`](super::merges::HeldMerges::merge_into) and
    /// [`Around::check`].
    pub(in super::super) fn finish<R: Read + Seek>(
        self,
        styles: &mut Styles,
        open: &mut Open<'_, R>,
    ) -> Result<Finished, Stop> {
        let mut edit = self.edit;
        self.formats.resolve(&mut edit, styles, open)?;
        let rows = self.rows.finish(&mut edit, &self.maker)?;
        let merges = self.merges.given();
        let edit = self.merges.merge_into(edit)?;
        let tables = self.tables.placed(edit.last_row());
        let around = Around {
            tables: edit.table_ranges(),
            merged: &merged_before(&edit, &merges),
            merges: &merges,
            filter: edit.filter_range().map(|range| (range, self.filter_line)),
        };
        around.check(&tables)?;
        let table_edits = following(&edit, rows.as_ref(), &tables);
        Ok(Finished {
            edit,
            part: self.part,
            writers: self.writers,
            clears: self.clears,
            rows,
            tables,
            table_edits,
        })
    }
}

/// The changes to the parts of the tables that cover the rows `rows` appended to
/// the sheet of `edit`, to which the tables `added` are added. None when the
/// worksheet keeps a filter, a merged range or a row where the edit does not see
/// it: what a table would grow over is not known.
fn following(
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

/// The ranges `edit` merges that no op of `merges` gave.
fn merged_before(edit: &SheetEdit, merges: &[(CellRange, u64)]) -> Vec<CellRange> {
    let given: HashSet<CellRange> = merges.iter().map(|(range, _)| *range).collect();
    let mut merged = edit.merged_ranges();
    merged.retain(|range| !given.contains(range));
    merged
}
