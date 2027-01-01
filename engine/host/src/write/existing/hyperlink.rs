//! The `hyperlink` op of an [`ExistingSheet`]: the links the part has on the
//! range of the op are removed from the edit, and the link is held until the
//! session saves. Nothing of the rows is changed, so the op is taken before and
//! after every op that writes them.

use super::ExistingSheet;
use crate::write::links::{HeldLinks, Link};
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::totals::{LinkedSheet, Totals};
use xlsx_graft_write::sheet::CellRange;

/// The links of a worksheet the workbook had that the session adds to.
#[derive(Default)]
pub(super) struct SheetLinks {
    /// Those the ops added.
    pub(super) held: HeldLinks,
    /// The bytes the relationships the part has take.
    pub(super) relationships: usize,
}

impl ExistingSheet<'_> {
    /// Whether the link of `range` that the part has, and that an op of the
    /// range removes, has a relationship.
    pub(in super::super) fn replaces_relationship(&mut self, range: CellRange) -> bool {
        self.edit.hyperlink_has_relationship(range)
    }

    /// Holds `link`, in place of those the part and an earlier op gave the same
    /// range. `totals` counts the links of the session's sheets and the bytes
    /// they take.
    ///
    /// # Errors
    ///
    /// The refusals of [`Totals::add_link`].
    pub(super) fn hyperlink(
        &mut self,
        run: &Run<'_>,
        link: Link,
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        self.edit.remove_hyperlinks(link.range);
        let replaced = self.links.held.bytes_at(link.range);
        let held = self.links.held.count() - usize::from(replaced.is_some());
        let sheet = LinkedSheet {
            links: self.edit.hyperlink_count() + held + 1,
            relationships: if link.is_external() {
                self.links.relationships
            } else {
                0
            },
        };
        totals.add_link(link.bytes, replaced, &sheet, run)?;
        self.links.held.hold(run.line, link);
        Ok(())
    }
}
