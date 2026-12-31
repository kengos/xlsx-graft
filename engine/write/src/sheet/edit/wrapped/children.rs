//! The children of a worksheet that `SheetEdit::open` finds inside the
//! `mc:AlternateContent` children of the root: the first of each kind, and
//! when an edit refuses the part for one ([`WrappedChildren`]).

use super::super::name::{Resolved, child_kind, is_markup};
use super::is_wrapper;
use crate::sheet::WorksheetChild;

/// The kinds that a call for the filter of the sheet changes.
pub(in crate::sheet::edit) const FILTER: [WorksheetChild; 2] =
    [WorksheetChild::AutoFilter, WorksheetChild::SortState];

/// The kinds that the range of a table is compared with or listed in: a table
/// shares no cell with the filter or a merged range of the sheet, and has a
/// `tablePart` in the `tableParts`. An edit that gives a table a range refuses
/// a part that keeps one of them in a wrapper.
pub(in crate::sheet::edit) const BESIDE_TABLE: [WorksheetChild; 3] = [
    WorksheetChild::TableParts,
    WorksheetChild::AutoFilter,
    WorksheetChild::MergeCells,
];

/// A child of the worksheet's schema that a wrapper of the root holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::sheet::edit) struct WrappedChild {
    pub(in crate::sheet::edit) kind: WorksheetChild,
    /// Which `mc:AlternateContent` child of the root holds it, from 1; one
    /// with no end tag is not counted.
    pub(in crate::sheet::edit) wrapper: usize,
    /// Where that wrapper starts in the part that was opened.
    pub(in crate::sheet::edit) offset: u64,
}

/// The first element of each kind that is a child of an `mc:Choice` or an
/// `mc:Fallback` of a wrapper, in the order of the part. A wrapper is an
/// `mc:AlternateContent` that is a child of the root, or of the `mc:Choice` or
/// `mc:Fallback` of another wrapper. An element that is deeper (the
/// `autoFilter` of a `customSheetView`) is not a child of the worksheet.
///
/// An edit whose result depends on a kind of child, because it changes that
/// kind or compares a range with it, refuses the part when a child of the kind
/// is here ([`first_of`](Self::first_of)). The child is neither read nor
/// changed: which `mc:Choice` an application takes is not known, so neither is
/// what the sheet holds. A call that changes another kind (the merged
/// ranges, the protection) does not ask here: only the wrappers that the
/// look-ahead of the placer finds refuse the part.
#[derive(Debug, Default)]
pub(in crate::sheet::edit) struct WrappedChildren {
    found: Vec<WrappedChild>,
    /// How many wrappers of the root started, and where the last one did.
    wrappers: usize,
    offset: u64,
    /// How many of the elements open, from the child of the root inwards, are
    /// a wrapper and its `mc:Choice` or `mc:Fallback` in turn.
    chain: usize,
}

impl WrappedChildren {
    /// The element `name` starts at `offset`, `depth` elements (the root
    /// included) inside; `opened` is whether it has an end tag.
    pub(in crate::sheet::edit) fn enter(
        &mut self,
        name: &Resolved<'_, '_>,
        depth: usize,
        opened: bool,
        offset: u64,
    ) {
        if depth != self.chain + 1 {
            return;
        }
        let in_wrapper = self.chain % 2 == 1;
        let links = if in_wrapper {
            opened && (is_markup(name, "Choice") || is_markup(name, "Fallback"))
        } else {
            is_wrapper(name, opened)
        };
        if links {
            if self.chain == 0 {
                self.wrappers += 1;
                self.offset = offset;
            }
            self.chain += 1;
        } else if self.chain > 0 && !in_wrapper {
            self.note(name);
        }
    }

    /// An element ends and leaves `depth` open, the root included.
    pub(in crate::sheet::edit) fn leave(&mut self, depth: usize) {
        self.chain = self.chain.min(depth.saturating_sub(1));
    }

    /// Records the element `name`, when it is the first of its kind.
    fn note(&mut self, name: &Resolved<'_, '_>) {
        let kind = child_kind(name).filter(|&kind| self.first_of(&[kind]).is_none());
        self.found.extend(kind.map(|kind| WrappedChild {
            kind,
            wrapper: self.wrappers,
            offset: self.offset,
        }));
    }

    /// The first element, in the order of the part, that is of one of `kinds`.
    pub(in crate::sheet::edit) fn first_of(
        &self,
        kinds: &[WorksheetChild],
    ) -> Option<WrappedChild> {
        (self.found.iter().copied()).find(|child| kinds.contains(&child.kind))
    }
}
