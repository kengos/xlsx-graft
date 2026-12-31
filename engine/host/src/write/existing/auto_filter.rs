//! [`HeldFilter`]: the last `autoFilter` op of an existing sheet, which waits
//! for the save with the line of its op, so that only the range that is
//! written is compared with the tables of the sheet.

use super::super::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, SheetEdit, SheetError};

/// The auto filter to set when the session saves.
#[derive(Default)]
pub(super) struct HeldFilter {
    /// The range of the last op (`None` to remove the filter) and the line of
    /// the op; `None` when no op was given.
    last: Option<(Option<CellRange>, u64)>,
}

impl HeldFilter {
    /// Holds the range `range` of the op on line `line`, in place of an
    /// earlier op's.
    pub(super) fn hold(&mut self, range: Option<CellRange>, line: u64) {
        self.last = Some((range, line));
    }

    /// The line of the op held; `None` when no op was given.
    pub(super) fn line(&self) -> Option<u64> {
        self.last.map(|(_, line)| line)
    }

    /// Sets the auto filter held in `edit`; does nothing when no op gave one.
    ///
    /// # Errors
    ///
    /// `auto_filter_table` at the line of the op, for a range that shares a
    /// cell with a table of the sheet.
    pub(super) fn set_in(self, edit: &mut SheetEdit) -> Result<(), Stop> {
        let Some((range, line)) = self.last else {
            return Ok(());
        };
        let set = edit.set_auto_filter(range);
        set.map_err(|error| refusal_at(line, &error))
    }
}

/// The `Stop` for the error `error` of setting the auto filter of the op on
/// line `line`.
fn refusal_at(line: u64, error: &SheetError) -> Stop {
    let SheetError::AutoFilterTable { table, .. } = error else {
        return Stop::io(error.to_string());
    };
    let reason = OpRefusal::AutoFilterTable;
    Stop::refused(line, "autoFilter", "/range", reason, &table.to_string())
}

#[cfg(test)]
mod tests;
