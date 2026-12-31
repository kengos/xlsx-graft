//! [`Finished`]: an [`ExistingSheet`] as the session saves it, with what the
//! ops held until then given to its edit.

use super::ExistingSheet;
use super::rows::RowsWritten;
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use std::collections::BTreeMap;
use std::io::{Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::{CellRange, SheetEdit};

impl ExistingSheet<'_> {
    /// The edit with the cell formats resolved, the rows of `appendRows` and
    /// `replaceRows` given to it, the ranges held merged and the auto filter
    /// set, when the session saves: the part, the line of the last op that
    /// wrote a value to each cell, the ranges the `merge` ops with
    /// `clearValues` cleared and the rows written come with it.
    ///
    /// # Errors
    ///
    /// See [`PendingFormats::resolve`], [`SheetRows::finish`],
    /// [`HeldMerges::merge_into`] and [`HeldFilter::set_in`].
    pub(in super::super) fn finish<R: Read + Seek>(
        self,
        styles: &mut Styles,
        open: &mut Open<'_, R>,
    ) -> Result<Finished, Stop> {
        let mut edit = self.edit;
        self.formats.resolve(&mut edit, styles, open)?;
        let rows = self.rows.finish(&mut edit, &self.maker)?;
        let mut edit = self.merges.merge_into(edit)?;
        self.filter.set_in(&mut edit)?;
        Ok(Finished {
            edit,
            part: self.part,
            lines: self.lines,
            clears: self.clears,
            rows,
        })
    }
}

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
