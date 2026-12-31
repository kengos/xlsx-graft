//! [`FilterScan`]: the `autoFilter`s of the root of the worksheet, as a child
//! or in place of one inside an `mc:AlternateContent`, and which
//! element that a change of the filter leaves out is first inside one.

use super::super::auto_filter::{PartFilter, REPLACED, WrappedChild};
use super::super::name::{Resolved, child_kind, is_markup};
use super::super::tag::attribute;
use crate::sheet::{CellRange, WorksheetChild};
use xlsx_graft_xml::events::BytesStart;

/// The elements of markup compatibility that hold a branch or are one
/// (ECMA-376-3:2015 §10.2).
const WRAPPERS: [&str; 3] = ["AlternateContent", "Choice", "Fallback"];

/// What the scan found so far.
#[derive(Default)]
pub(super) struct FilterScan {
    found: PartFilter,
    /// How many of the elements open below the root, from its child down, are
    /// an `mc:AlternateContent` and the branches and wrappers inside it, with
    /// no other element between them.
    wrappers: usize,
    /// How many children of the root were an `mc:AlternateContent`.
    children: usize,
}

impl FilterScan {
    /// The element `start`, whose name resolves to `name`, starts at `depth` (1
    /// for a child of the root); `opened` is whether it has an end tag.
    pub(super) fn enter(
        &mut self,
        (name, start): (&Resolved<'_, '_>, &BytesStart<'_>),
        depth: usize,
        opened: bool,
    ) {
        if depth != self.wrappers.saturating_add(1) {
            return;
        }
        if depth == 1 && is_markup(name, "AlternateContent") {
            self.children = self.children.saturating_add(1);
            self.wrappers = usize::from(opened);
        } else if depth > 1 && opened && WRAPPERS.iter().any(|local| is_markup(name, local)) {
            self.wrappers = depth;
        } else if let Some(kind) = child_kind(name).filter(|kind| REPLACED.contains(kind)) {
            if kind == WorksheetChild::AutoFilter {
                self.found.has_filter = true;
                let range = attribute(start, "ref");
                let range = range.and_then(|text| CellRange::parse(text.trim()).ok());
                self.found.ranges.extend(range);
            }
            if depth > 1 {
                let wrapper = self.children;
                (self.found.wrapped).get_or_insert(WrappedChild { wrapper, kind });
            }
        }
    }

    /// The element at `depth` ends.
    pub(super) fn leave(&mut self, depth: usize) {
        self.wrappers = self.wrappers.min(depth.saturating_sub(1));
    }

    /// What the part has, when it is read to its end.
    pub(super) fn finish(self) -> PartFilter {
        self.found
    }
}
