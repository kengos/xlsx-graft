//! [`FilterScan`]: whether the root of the worksheet has an `autoFilter`, as
//! a child or in place of one, inside an `mc:AlternateContent`.

use super::super::auto_filter::PartFilter;
use super::super::name::{Resolved, is_main, is_markup};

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
    /// The element `name` starts at `depth` (1 for a child of the root);
    /// `opened` is whether it has an end tag.
    pub(super) fn enter(&mut self, name: &Resolved<'_, '_>, depth: usize, opened: bool) {
        if depth != self.wrappers.saturating_add(1) {
            return;
        }
        if depth == 1 && is_markup(name, "AlternateContent") {
            self.children = self.children.saturating_add(1);
            self.wrappers = usize::from(opened);
        } else if depth > 1 && opened && WRAPPERS.iter().any(|local| is_markup(name, local)) {
            self.wrappers = depth;
        } else if is_main(name, "autoFilter") {
            match depth {
                1 => self.found.child = true,
                _ => self.found.wrapper = self.found.wrapper.or(Some(self.children)),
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
