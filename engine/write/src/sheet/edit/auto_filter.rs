//! The `autoFilter` a `SheetEdit` sets or removes, and whether the part has
//! one. The `autoFilter` of the part is replaced (written at its `Due`),
//! never edited, and the `sortState` of the part is left out with it
//! ([`REPLACED`]).

use super::SheetEdit;
use super::tag::attribute;
use super::wrapped::WrappedChild;
use crate::sheet::auto_filter::write_auto_filter;
use crate::sheet::{CellRange, SheetError, WorksheetChild};
use std::io::{self, Write};
use xlsx_graft_xml::events::BytesStart;

/// The kinds of child of the root that a change of the filter leaves out of
/// the part: the filter, and its sort. `apply` leaves out the children of
/// these kinds, and a part that has one inside an `mc:AlternateContent`, where
/// it cannot be left out, is refused.
pub(super) const REPLACED: [WorksheetChild; 2] =
    [WorksheetChild::AutoFilter, WorksheetChild::SortState];

/// What the part has of the filter of the sheet and its sort.
#[derive(Debug, Default)]
pub(super) struct PartFilter {
    /// Whether it has an `autoFilter`, as a child of the root or in place of
    /// one, in any branch of an `mc:AlternateContent`.
    pub(super) has_filter: bool,
    /// The `ref` of each such `autoFilter` that can be read as a range.
    pub(super) ranges: Vec<CellRange>,
    /// The first element of a kind of [`REPLACED`] that is in place of a child
    /// of the root in a branch of an `mc:AlternateContent`.
    pub(super) wrapped: Option<WrappedChild>,
}

/// The last `set_auto_filter` call and what the part had.
#[derive(Debug)]
pub(super) struct AutoFilterEdit {
    part: PartFilter,
    /// The range of the last call: `Some(None)` for a call that removes the
    /// filter, `None` when there was no call.
    request: Option<Option<CellRange>>,
}

impl PartFilter {
    /// Notes the element `start`, of the kind `kind`, a child of the root or,
    /// with `wrapped`, in place of one.
    pub(super) fn note(
        &mut self,
        kind: WorksheetChild,
        wrapped: Option<WrappedChild>,
        start: &BytesStart<'_>,
    ) {
        if !REPLACED.contains(&kind) {
            return;
        }
        if kind == WorksheetChild::AutoFilter {
            self.has_filter = true;
            let range = attribute(start, "ref");
            let range = range.and_then(|text| CellRange::parse(text.trim()).ok());
            self.ranges.extend(range);
        }
        self.wrapped = self.wrapped.or(wrapped);
    }
}

impl AutoFilterEdit {
    pub(super) fn new(part: PartFilter) -> Self {
        Self {
            part,
            request: None,
        }
    }

    /// Whether the call changes the part: a range does, and so does a removal
    /// when the part has an `autoFilter`. One inside an `mc:AlternateContent`
    /// counts, so that the part is refused and not left with its filter. A
    /// `sortState` alone does not count: it is not the sort of a filter.
    pub(super) fn changed(&self) -> bool {
        (self.request).is_some_and(|range| range.is_some() || self.part.has_filter)
    }

    /// The kind the part is refused for at the `mc:AlternateContent` that is
    /// the `number`th among the children of the root: the call changes the
    /// filter, and the first element of [`REPLACED`] in a wrapper is in this
    /// one.
    pub(super) fn refused_at(&self, number: usize) -> Option<WorksheetChild> {
        let wrapped = self.part.wrapped.filter(|_| self.changed())?;
        (wrapped.wrapper == number).then_some(wrapped.kind)
    }

    /// Writes the `autoFilter` of the range set, nothing for a removal.
    pub(super) fn write_new(&self, out: &mut dyn Write, prefix: &str) -> io::Result<()> {
        (self.request.flatten().iter()).try_for_each(|&range| write_auto_filter(out, range, prefix))
    }
}

impl SheetEdit {
    /// The ranges of the auto filter the sheet has now: the one of the last
    /// [`set_auto_filter`](Self::set_auto_filter) call, or, when there was none,
    /// the `ref` of each `autoFilter` of the part (one inside an
    /// `mc:AlternateContent` that is a child of the root included, in any of
    /// its branches, so there may be several). A `ref` that cannot be read as
    /// a range is not among them.
    #[must_use]
    pub fn auto_filter_ranges(&self) -> &[CellRange] {
        match &self.auto_filter.request {
            Some(range) => range.as_slice(),
            None => &self.auto_filter.part.ranges,
        }
    }

    /// Sets the range of the sheet's auto filter, from its header row to its
    /// last row, or removes the auto filter for `None`. The last call wins.
    ///
    /// The `autoFilter` of the part is replaced or left out whole, with its
    /// conditions (`filterColumn`) and its sort, and the `sortState` that
    /// follows it is left out too. The rows that a condition hid stay hidden,
    /// and the `filterMode` of the `sheetPr` stays. The `autoFilter` of a
    /// custom view and of a table is not touched. Removing the auto filter of
    /// a sheet that has none changes nothing.
    ///
    /// A part whose `autoFilter` or `sortState` is inside an
    /// `mc:AlternateContent` that is a child of the root, in any of its
    /// branches, is refused when the edit is written, for a range and for
    /// `None`: see "A part that is refused" of [`apply`](Self::apply). With
    /// `None`, a `sortState` of a sheet that has no `autoFilter` stays, inside
    /// an `mc:AlternateContent` or not, and does not refuse the part.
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
