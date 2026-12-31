//! [`WrapScan`]: the elements that are a child of the root of the worksheet,
//! or in place of one inside an `mc:AlternateContent`, in any of its branches.

use super::super::name::{Resolved, child_kind, is_markup};
use super::super::wrapped::WrappedChild;
use crate::sheet::WorksheetChild;

/// The elements of markup compatibility that hold a branch or are one
/// (ECMA-376-3:2015 §10.2).
const WRAPPERS: [&str; 3] = ["AlternateContent", "Choice", "Fallback"];

/// An element of a kind the schema gives the root as a child.
#[derive(Debug, Clone, Copy)]
pub(super) struct Found {
    /// Its kind.
    pub(super) kind: WorksheetChild,
    /// The wrapper it is in; `None` for a child of the root.
    pub(super) wrapped: Option<WrappedChild>,
}

/// Where the scan is.
#[derive(Default)]
pub(super) struct WrapScan {
    /// How many of the elements open below the root, from its child down, are
    /// an `mc:AlternateContent` and the branches and wrappers inside it, with
    /// no other element between them.
    wrappers: usize,
    /// How many children of the root were an `mc:AlternateContent`.
    children: usize,
}

impl WrapScan {
    /// The element whose name resolves to `name` starts at `depth` (1 for a
    /// child of the root); `opened` is whether it has an end tag.
    pub(super) fn enter(
        &mut self,
        name: &Resolved<'_, '_>,
        depth: usize,
        opened: bool,
    ) -> Option<Found> {
        if depth != self.wrappers.saturating_add(1) {
            return None;
        }
        if depth == 1 && is_markup(name, "AlternateContent") {
            self.children = self.children.saturating_add(1);
            self.wrappers = usize::from(opened);
            return None;
        }
        if depth > 1 && opened && WRAPPERS.iter().any(|local| is_markup(name, local)) {
            self.wrappers = depth;
            return None;
        }
        let wrapper = self.children;
        child_kind(name).map(|kind| Found {
            kind,
            wrapped: (depth > 1).then_some(WrappedChild { wrapper, kind }),
        })
    }

    /// The element at `depth` ends.
    pub(super) fn leave(&mut self, depth: usize) {
        self.wrappers = self.wrappers.min(depth.saturating_sub(1));
    }
}
