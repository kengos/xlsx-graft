//! The frozen panes a `SheetEdit` sets, and whether the part has a `pane`
//! now. `panes/stream.rs` writes the `sheetViews`.

mod stream;

use super::SheetEdit;
use crate::sheet::{FrozenPanes, SheetError};
use std::io::{self, Write};

/// The `freeze_panes` call and what the part had.
#[derive(Debug)]
pub(super) struct PaneEdit {
    /// Whether the first `sheetView` of `workbookViewId` 0 has a `pane`.
    has_pane: bool,
    /// Whether the part has a `sheetViews`.
    has_views: bool,
    /// The last `freeze_panes` call.
    request: Option<FrozenPanes>,
}

impl PaneEdit {
    pub(super) fn new(has_pane: bool, has_views: bool) -> Self {
        Self {
            has_pane,
            has_views,
            request: None,
        }
    }

    /// Freezes `rows` and `columns`, as `SheetEdit::freeze_panes` says.
    pub(super) fn freeze(&mut self, rows: u32, columns: u16) -> Result<(), SheetError> {
        self.request = Some(FrozenPanes::new(rows, columns)?);
        Ok(())
    }

    /// Whether the call changes the part: it freezes something, or it
    /// freezes nothing in a part that has a `pane`.
    pub(super) fn changed(&self) -> bool {
        let freezes = |panes: &FrozenPanes| panes.pane_attributes().is_some();
        self.request
            .as_ref()
            .is_some_and(|panes| freezes(panes) || self.has_pane)
    }

    /// Whether the part needs a `sheetViews` written because a height is set:
    /// `heights` (a `set_row_height` call set a height, or a row of the rows
    /// `append_rows` or `replace_rows` took has one) and the part has no
    /// `sheetViews`. A `freeze_panes` call does not change the result; when
    /// it freezes, `write_new` writes the `sheetViews` with the `pane`.
    pub(super) fn adds_views(&self, heights: bool) -> bool {
        heights && !self.has_views
    }

    /// Writes a new `sheetViews`, with the panes when the request freezes
    /// something, else with a `sheetView` that freezes nothing. It always
    /// writes, because it is called only for a part that has no `sheetViews`
    /// and either the request freezes something or `adds_views` is true.
    pub(super) fn write_new(&self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        (self.request.unwrap_or(FrozenPanes::NONE)).write_sheet_views(out, prefix)
    }
}

impl SheetEdit {
    /// Freezes the top `rows` rows and the left `columns` columns in the
    /// first `sheetView` of `workbookViewId` 0, writing its `pane` and
    /// `selection` and removing the ones it had; 0 and 0 unfreeze it. A
    /// `sheetView` that is not there is added.
    ///
    /// # Errors
    ///
    /// [`SheetError::FreezeRange`], as
    /// [`FrozenPanes::new`](crate::sheet::FrozenPanes::new) says. Nothing changes.
    pub fn freeze_panes(&mut self, rows: u32, columns: u16) -> Result<(), SheetError> {
        self.panes.freeze(rows, columns)
    }
}
