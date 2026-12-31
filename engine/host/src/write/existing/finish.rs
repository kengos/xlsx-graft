//! [`ExistingSheet::finish`]: what an existing sheet gives the save, once its
//! cell formats are resolved, its ranges merged, its filter compared with its
//! tables and its rows given to the edit.

use super::rows::RowsWritten;
use super::{ExistingSheet, auto_filter};
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use std::collections::BTreeMap;
use std::io::{Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::{CellRange, SheetEdit};

/// An [`ExistingSheet`] when the session saves it.
pub(in super::super) struct Finished {
    pub(in super::super) edit: SheetEdit,
    /// The worksheet part of the edit.
    pub(in super::super) part: PartName,
    /// The line of the last op that wrote a value to each cell.
    pub(in super::super) lines: BTreeMap<CellRef, u64>,
    /// The ranges the `merge` ops with `clearValues` cleared, each with the
    /// line of its op.
    pub(in super::super) clears: Vec<(CellRange, u64)>,
    /// The op and the rows that `appendRows` or `replaceRows` ops wrote; `None`
    /// when neither op named the sheet.
    pub(in super::super) rows: Option<RowsWritten>,
}

impl ExistingSheet<'_> {
    /// The edit with the cell formats resolved, the ranges held merged and the
    /// rows of `appendRows` and `replaceRows` given to it, when the session
    /// saves: the part, the line of the last op that wrote a value to each
    /// cell, the ranges the `merge` ops with `clearValues` cleared and the
    /// rows written come with it.
    ///
    /// # Errors
    ///
    /// See [`PendingFormats::resolve`](super::formats::PendingFormats::resolve),
    /// [`HeldMerges::merge_into`](super::merges::HeldMerges::merge_into),
    /// [`auto_filter::check`] and
    /// [`SheetRows::finish`](super::rows::SheetRows::finish).
    pub(in super::super) fn finish<R: Read + Seek>(
        self,
        styles: &mut Styles,
        open: &mut Open<'_, R>,
    ) -> Result<Finished, Stop> {
        let mut edit = self.edit;
        self.formats.resolve(&mut edit, styles, open)?;
        let mut edit = self.merges.merge_into(edit)?;
        auto_filter::check(self.filter, edit.table_ranges())?;
        let rows = self.rows.finish(&mut edit, &self.maker)?;
        Ok(Finished {
            edit,
            part: self.part,
            lines: self.lines,
            clears: self.clears,
            rows,
        })
    }
}
