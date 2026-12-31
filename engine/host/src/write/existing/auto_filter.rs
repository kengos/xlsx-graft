//! The `autoFilter` op of an [`ExistingSheet`], applied to the `SheetEdit`
//! when the op is read, and the range it leaves, which is compared with the
//! tables of the sheet when the session saves: only the range of the last op
//! is, at the line of that op.

use super::ExistingSheet;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{AutoFilter, CellRange};

/// The range of the last `autoFilter` op, with the line of the op; `None` when
/// no `autoFilter` op named the sheet and when the last one removed the filter.
pub(super) type HeldFilter = Option<(CellRange, u64)>;

impl ExistingSheet<'_> {
    /// Gives the sheet the filter of `range`, or none when it is `None`, in
    /// place of the filter the sheet has.
    pub(super) fn auto_filter(&mut self, run: &Run<'_>, range: Option<CellRange>) {
        match range {
            Some(range) => self.edit.set_auto_filter(AutoFilter::new(range)),
            None => self.edit.remove_auto_filter(),
        }
        self.filter = range.map(|range| (range, run.line));
    }
}

/// Compares the range `held` with `tables`, the ranges of the tables of the
/// sheet.
///
/// # Errors
///
/// `auto_filter_table` at the line of the op when the range shares a cell with
/// a table, with the first such range of `tables` as the hint.
pub(super) fn check(held: HeldFilter, tables: &[CellRange]) -> Result<(), Stop> {
    let found = held.and_then(|(range, line)| {
        let table = tables.iter().find(|table| table.overlaps(range))?;
        Some((table, line))
    });
    found.map_or(Ok(()), |(table, line)| {
        let reason = OpRefusal::AutoFilterTable;
        let hint = table.to_string();
        Err(Stop::refused(line, "autoFilter", "/range", reason, &hint))
    })
}
