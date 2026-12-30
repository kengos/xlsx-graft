//! [`SheetChanges`]: the renames and deletes of a
//! [`StructureEdit`](super::StructureEdit), for the formulas written after
//! the calls that made them.
//!
//! [`StructureEdit::apply`](super::StructureEdit::apply) rewrites the
//! formulas the workbook had. A formula a caller adds to a worksheet is not
//! among them: the caller gives these changes to what writes that formula.

use super::change::{Change, SheetIds};
use super::parts::text::Context;
use std::collections::BTreeMap;
use std::rc::Rc;
use xlsx_graft_formula::analyze;

/// The renames and deletes a [`StructureEdit`](super::StructureEdit) had made
/// when [`StructureEdit::sheet_changes`](super::StructureEdit::sheet_changes)
/// was called, in the order of the calls. A rename or a delete made after
/// that call is not among them.
///
/// A clone shares the list of changes.
#[derive(Debug, Clone)]
pub struct SheetChanges {
    context: Rc<Context>,
}

impl SheetChanges {
    /// The `changes`; `ids` gives the number of each sheet name that the
    /// deletes in `changes` refer to.
    pub(super) fn new(changes: Rc<Vec<Change>>, ids: Rc<SheetIds>) -> Self {
        Self {
            context: Rc::new(Context::new(changes, ids, BTreeMap::new())),
        }
    }

    /// `raw`, the text of a formula with its `_xHHHH_` escapes still in it,
    /// with the changes from the index `from` on applied in their order, as
    /// [`StructureEdit::apply`](super::StructureEdit::apply) applies them to
    /// the formulas of the workbook. The answer has the escapes undone, and
    /// is `None` when none of those changes touches the formula.
    ///
    /// A delete leaves a sheet name that qualifies no operand as it is, and a
    /// rename can change how a name written without quotes is read, and this
    /// method reports neither. A formula of a rule is free of both:
    /// [`prepare_rule`](crate::formula::prepare_rule) refuses a formula that
    /// holds such a name or would be read otherwise after a rename.
    pub(crate) fn follow(&self, raw: &str, from: usize) -> Option<String> {
        let judged = self.context.judge_formula(analyze(raw), from);
        judged.rewritten.map(|rewritten| rewritten.text)
    }
}
