//! The `autoFilter` a `SheetEdit` sets or removes, and whether the part has
//! one. The `autoFilter` of the part is replaced (written at its `Due`),
//! never edited, and the `sortState` of the part is left out with it.

use super::SheetEdit;
use crate::sheet::auto_filter::write_auto_filter;
use crate::sheet::{CellRange, SheetError};
use std::io::{self, Write};

/// The last `set_auto_filter` call and what the part had.
#[derive(Debug)]
pub(super) struct AutoFilterEdit {
    /// Whether the part has an `autoFilter`.
    has: bool,
    /// The range of the last call: `Some(None)` for a call that removes the
    /// filter, `None` when there was no call.
    request: Option<Option<CellRange>>,
}

impl AutoFilterEdit {
    pub(super) fn new(has: bool) -> Self {
        Self { has, request: None }
    }

    /// Whether the call changes the part: a range does, and so does a removal
    /// when the part has an `autoFilter`.
    pub(super) fn changed(&self) -> bool {
        self.request
            .is_some_and(|range| range.is_some() || self.has)
    }

    /// Writes the `autoFilter` of the range set, nothing for a removal.
    pub(super) fn write_new(&self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        (self.request.flatten().iter()).try_for_each(|&range| write_auto_filter(out, range, prefix))
    }
}

impl SheetEdit {
    /// Sets the range of the sheet's auto filter, from its header row to its
    /// last row, or removes the auto filter for `None`. The last call wins.
    ///
    /// The `autoFilter` of the part is replaced or left out whole, with its
    /// conditions (`filterColumn`) and its sort, and the `sortState` that
    /// follows it is left out too. The rows that a condition hid stay hidden,
    /// and the `filterMode` of the `sheetPr` stays. The `autoFilter` of a
    /// custom view and of a table is not touched. Removing the auto filter of
    /// a sheet that has none changes nothing, and one that is inside an
    /// `mc:AlternateContent` is not found.
    ///
    /// Excel keeps the range in a hidden defined name of the sheet too:
    /// [`StructureEdit::set_auto_filter`](crate::structure::StructureEdit::set_auto_filter)
    /// writes it, and a caller makes both calls.
    ///
    /// # Errors
    ///
    /// [`SheetError::AutoFilterTable`] for a range that shares a cell with a
    /// table of the sheet, which has a filter of its own. Nothing changes
    /// when an error is returned.
    pub fn set_auto_filter(&mut self, range: Option<CellRange>) -> Result<(), SheetError> {
        if let Some(range) = range
            && let Some(table) = self.merges.table_over(range)
        {
            return Err(SheetError::AutoFilterTable { range, table });
        }
        self.auto_filter.request = Some(range);
        Ok(())
    }
}
