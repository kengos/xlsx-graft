//! The `autoFilter` op of an [`ExistingSheet`], applied to the `SheetEdit`
//! when the op is read. The filter the sheet has when the session saves is
//! compared with its tables then (`tables/overlaps.rs`): only the range of the
//! last op is, at the line of that op.

use super::ExistingSheet;
use crate::write::op_run::Run;
use xlsx_graft_write::sheet::{AutoFilter, CellRange};

impl ExistingSheet<'_> {
    /// Gives the sheet the filter of `range`, or none when it is `None`, in
    /// place of the filter the sheet has.
    pub(super) fn auto_filter(&mut self, run: &Run<'_>, range: Option<CellRange>) {
        match range {
            Some(range) => self.edit.set_auto_filter(AutoFilter::new(range)),
            None => self.edit.remove_auto_filter(),
        }
        self.filter_line = range.map(|_| run.line);
    }
}
