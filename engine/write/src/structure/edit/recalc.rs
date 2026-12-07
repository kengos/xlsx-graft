//! [`StructureEdit::recalculate_on_load`] and [`StructureEdit::set_application`]:
//! the two calls after which `apply` makes a reader of the saved workbook
//! calculate the formulas again (`apply.rs`, `rewrite/plan.rs`, `app.rs`).

use super::StructureEdit;

/// The application name [`StructureEdit::set_application`] writes to
/// `docProps/app.xml` (ECMA-376-1:2016 §22.2.2.1), with no version.
pub const APPLICATION_NAME: &str = "xlsx-graft";

impl StructureEdit<'_> {
    /// Makes `apply` ask a reader to calculate every formula of the workbook
    /// when it opens it: `calcPr` of the workbook part gets
    /// `fullCalcOnLoad="1"` (ECMA-376-1:2016 §18.2.2), one is added when the
    /// part has none, and the calcChain part (§12.3.1, `calcChain` element
    /// §18.6.2), its relationship from the workbook part and its Override are
    /// removed, since the chain names cells that hold formulas no longer.
    ///
    /// A caller that writes formulas into the workbook calls this: the
    /// formulas it writes have no cached value, or a stale one.
    ///
    /// `apply` returns [`WriteError::GraphIncomplete`](crate::WriteError)
    /// before changing anything when the workbook has a calcChain part and
    /// the package's relationships were not all read, so the relationships
    /// that target the part are not all known, as `apply` does for a deleted
    /// sheet. A workbook with no calcChain part is not affected by that.
    /// A workbook whose relationship to the calcChain part names a part the
    /// package lacks is not opened: `open` returns `Ok(None)`.
    pub fn recalculate_on_load(&mut self) {
        self.state.recalculate = true;
    }

    /// Makes `apply` write [`APPLICATION_NAME`] as the `Application` of the
    /// app part (`docProps/app.xml`, ECMA-376-1:2016 §22.2.2.1): the content
    /// of the `Application` element is replaced, and an `Application` is
    /// added at the end of the root when it has none; when it has more than
    /// one, the content of each is replaced. The added `Application` takes
    /// the prefix of the root's name, whatever namespace the root has. A
    /// package with no app part, or one that cannot be read as XML, is left
    /// as it is.
    ///
    /// A reader that sees `Microsoft Excel` as the `Application` may show the
    /// cached values of the formulas as they are; another `Application` makes
    /// it calculate the formulas.
    pub fn set_application(&mut self) {
        self.state.application = true;
    }
}
