//! The filter a `SheetEdit` sets or removes, and whether the part has one. An
//! `autoFilter` of the part is replaced (written at its `Due`), never edited,
//! and the `sortState` beside it, the sort made in the filter, goes with it.

use super::SheetEdit;
use crate::sheet::{AutoFilter, CellRange};
use std::io::{self, Write};

/// The `set_auto_filter` or `remove_auto_filter` call and what the part had.
#[derive(Debug)]
pub(super) struct FilterEdit {
    /// Whether the part has an `autoFilter`.
    has: bool,
    /// Whether the part has a `sortState`.
    has_sort: bool,
    /// The last call: `Some(Some(_))` for `set_auto_filter`, `Some(None)` for
    /// `remove_auto_filter`.
    request: Option<Option<AutoFilter>>,
}

impl FilterEdit {
    pub(super) fn new(has: bool, has_sort: bool) -> Self {
        Self {
            has,
            has_sort,
            request: None,
        }
    }

    /// Whether the call changes the part: `set_auto_filter` does,
    /// `remove_auto_filter` does when the part has an `autoFilter`.
    pub(super) fn changed(&self) -> bool {
        match self.request {
            None => false,
            Some(request) => request.is_some() || self.has,
        }
    }

    /// Whether the call leaves out a `sortState` of the part.
    pub(super) fn removes_sort(&self) -> bool {
        self.has_sort && self.changed()
    }

    /// Writes the `autoFilter` of `set_auto_filter`, nothing for
    /// `remove_auto_filter`.
    pub(super) fn write_new(&self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        (self.request.iter().flatten()).try_for_each(|filter| filter.write(out, prefix))
    }
}

impl SheetEdit {
    /// Gives the sheet the filter `filter`, in place of the one it has: the
    /// conditions of the part's `autoFilter` (`filterColumn`) and the sort made
    /// in it (`sortState`, in the element and beside it) are not kept. The
    /// rows a condition hid stay hidden, and the `filterMode` of `sheetPr`
    /// stays as it is.
    ///
    /// The range is not checked: the caller compares it with
    /// [`table_ranges`](Self::table_ranges), since the
    /// filter of a sheet and a table share no cell, and sets the defined
    /// name of the range with
    /// [`StructureEdit::set_filter_name`](crate::structure::StructureEdit::set_filter_name)
    /// in the same edit.
    pub fn set_auto_filter(&mut self, filter: AutoFilter) {
        self.filter.request = Some(Some(filter));
    }

    /// Removes the filter of the sheet, with its conditions and its sort. A
    /// sheet with no filter is left as it is, a `sortState` it has included.
    pub fn remove_auto_filter(&mut self) {
        self.filter.request = Some(None);
    }

    /// The `ref` of each table of the sheet, in the order of the sheet's
    /// relationships, read when the sheet was opened; a table whose `ref` is
    /// left out or is not a range is not in the list.
    #[must_use]
    pub fn table_ranges(&self) -> &[CellRange] {
        self.merges.tables()
    }
}
