//! [`ExistingSheet::finish`]: what an existing sheet gives the save, once its
//! cell formats are resolved, its rows given to the edit, its ranges merged,
//! and the tables added given their ranges and compared with what the sheet
//! holds.

use super::follow::{following, replace_table};
use super::rows::RowsWritten;
use super::{ExistingSheet, Writer};
use crate::write::links::PlacedLink;
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use crate::write::tables::{Around, PlacedTable};
use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_package::PartName;
use xlsx_graft_write::notes::{Note, SheetNotes};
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
    /// The links to add to the sheet, in the order they are written.
    pub(in super::super) links: Vec<PlacedLink>,
    /// The notes to add to the sheet, in the order of their ops, and those it has;
    /// `None` when no op gave one.
    pub(in super::super) notes: Option<(SheetNotes, Vec<Note>)>,
    /// The changes to the parts of the tables the sheet had.
    pub(in super::super) table_edits: Vec<TableEdit>,
}

impl ExistingSheet<'_> {
    /// The edit with the cell formats resolved, the rows of `appendRows` and
    /// `replaceRows` given to it and the ranges held merged, when the session
    /// saves: the part, the last op that wrote a value to each
    /// cell, the ranges the `merge` ops with `clearValues` cleared, the
    /// rows written, the tables, the links and the notes to add come with it. A table whose op gave
    /// no `lastRow` ends at the last row of the sheet, the rows appended
    /// included. The tables the sheet had that cover the rows appended, and the one
    /// whose rows were replaced, are given their new range.
    ///
    /// # Errors
    ///
    /// See [`PendingFormats::resolve`](super::formats::PendingFormats::resolve),
    /// [`SheetRows::finish`](super::rows::SheetRows::finish),
    /// [`replace_table`],
    /// [`HeldMerges::merge_into`](super::merges::HeldMerges::merge_into),
    /// [`Around::check_replaced`], [`Around::check`] and [`HeldLinks::placed`],
    /// in this order.
    ///
    /// [`HeldLinks::placed`]: crate::write::links::HeldLinks::placed
    pub(in super::super) fn finish<R: Read + Seek>(
        self,
        styles: &mut Styles,
        open: &mut Open<'_, R>,
    ) -> Result<Finished, Stop> {
        let mut edit = self.edit;
        self.formats.resolve(&mut edit, styles, open)?;
        let rows = self.rows.finish(&mut edit, &self.maker)?;
        // The ranges to merge are compared with the new range of the table.
        let replaced = replace_table(&mut edit, rows.as_ref(), open)?;
        let merges = self.merges.given();
        let edit = self.merges.merge_into(edit)?;
        let tables = self.tables.placed(edit.last_row());
        let around = Around {
            tables: edit.table_ranges(),
            merged: &merged_before(&edit, &merges),
            merges: &merges,
            filter: edit.filter_range().map(|range| (range, self.filter_line)),
        };
        if let Some(replaced) = &replaced {
            around.check_replaced(replaced.range, replaced.line)?;
        }
        around.check(&tables)?;
        // Only a link added is compared with those the part has.
        let had: Vec<CellRange> = match self.links.held.count() {
            0 => Vec::new(),
            _ => edit.hyperlink_ranges().collect(),
        };
        let links = self.links.held.placed(&had)?;
        let mut table_edits = following(&edit, rows.as_ref(), &tables, &self.shared);
        table_edits.extend(replaced.map(|replaced| replaced.table_edit));
        Ok(Finished {
            edit,
            part: self.part,
            writers: self.writers,
            clears: self.clears,
            rows,
            tables,
            links,
            notes: self.notes.had.map(|had| (had, self.notes.held.given())),
            table_edits,
        })
    }
}

/// The ranges `edit` merges that no op of `merges` gave.
fn merged_before(edit: &SheetEdit, merges: &[(CellRange, u64)]) -> Vec<CellRange> {
    let given: HashSet<CellRange> = merges.iter().map(|(range, _)| *range).collect();
    let mut merged = edit.merged_ranges();
    merged.retain(|range| !given.contains(range));
    merged
}
