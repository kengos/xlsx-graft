//! The filter a `SheetEdit` sets or removes, and whether the part has one. An
//! `autoFilter` of the part is replaced (written at its `Due`), never edited,
//! and the `sortState` beside it, the sort made in the filter, goes with it. One
//! of the two in an `mc:AlternateContent` refuses the part.

use super::SheetEdit;
use super::refuse::refuse;
use super::wrapped::{WrappedChild, WrappedChildren};
use crate::error::WriteError;
use crate::sheet::{AutoFilter, CellRange, WorksheetChild};
use std::io::{self, Write};

/// The `set_auto_filter` or `remove_auto_filter` call and what the part had.
#[derive(Debug)]
pub(super) struct FilterEdit {
    /// Whether the part has an `autoFilter`, a child of the root or in an
    /// `mc:AlternateContent`.
    has: bool,
    /// The `ref` of the `autoFilter` that is a child of the root; `None` when
    /// there is none and when its `ref` is left out or is not a range.
    range: Option<CellRange>,
    /// The first `autoFilter` or `sortState` in an `mc:AlternateContent`.
    wrapped: Option<WrappedChild>,
    /// The last call: `Some(Some(_))` for `set_auto_filter`, `Some(None)` for
    /// `remove_auto_filter`.
    request: Option<Option<AutoFilter>>,
}

impl FilterEdit {
    /// `at_root` is whether the root has an `autoFilter` child, and `range` its
    /// `ref`.
    pub(super) fn new(
        (at_root, range): (bool, Option<CellRange>),
        wrapped: &WrappedChildren,
    ) -> Self {
        let filter = wrapped.first_of(&[WorksheetChild::AutoFilter]);
        Self {
            has: at_root || filter.is_some(),
            range,
            wrapped: wrapped.first_of(&[WorksheetChild::AutoFilter, WorksheetChild::SortState]),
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

    /// Refuses the part at the `mc:AlternateContent` number `wrapper` of the
    /// root when the call changes the part and that wrapper is the first that
    /// holds an `autoFilter` or a `sortState`, which would stay there.
    pub(super) fn wrapper(&self, wrapper: usize) -> Result<(), WriteError> {
        match self.wrapped.filter(|child| child.wrapper == wrapper) {
            Some(child) if self.changed() => Err(refuse(child.offset, child.kind)),
            _ => Ok(()),
        }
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

    /// The range of the filter the sheet has now: the one `set_auto_filter`
    /// gave it, or, when no call set or removed the filter, the `ref` of the
    /// `autoFilter` of the part. `None` for a sheet with no filter, for an
    /// `autoFilter` whose `ref` is left out or is not a range, and for one that
    /// the part has only in an `mc:AlternateContent`: a caller that adds a table
    /// need not look for that one, since
    /// [`add_table_part`](Self::add_table_part) refuses such a part.
    #[must_use]
    pub fn filter_range(&self) -> Option<CellRange> {
        match self.filter.request {
            Some(request) => request.map(AutoFilter::range),
            None => self.filter.range,
        }
    }

    /// The `ref` of each table of the sheet, in the order of the sheet's
    /// relationships, read when the sheet was opened; a table whose `ref` is
    /// left out or is not a range is not in the list.
    #[must_use]
    pub fn table_ranges(&self) -> &[CellRange] {
        self.merges.tables()
    }
}
