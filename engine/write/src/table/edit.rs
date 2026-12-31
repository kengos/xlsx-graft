//! [`TableEdit`]: a change to the part of a table the workbook had, given to a
//! [`PackageEdit`](crate::PackageEdit) as a rewriter (`edit/rewriter.rs`).

mod rewriter;
#[cfg(test)]
mod tests;

use crate::sheet::CellRange;
use crate::{PackageEdit, WriteError, WriteLimits};
use rewriter::TableRewriter;
use std::io::{Read, Seek};
use xlsx_graft_package::PartName;

/// A change to the part of an [`ExistingTable`](super::ExistingTable).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableEdit {
    /// The part of the table.
    pub part: PartName,
    /// What changes.
    pub change: TableChange,
}

/// What a [`TableEdit`] changes. What it does not name is written as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableChange {
    /// The table covers `range`, over the columns it has: the `ref` of the table
    /// and of its `autoFilter`. The conditions of the filter and the sort it
    /// records are kept, and `insertRow` is removed. For a table that is
    /// [`extendable`](super::ExistingTable::extendable).
    Extend {
        /// The new `ref`.
        range: CellRange,
    },
    /// A value was written to the empty row Excel shows to type in: `insertRow`
    /// is removed.
    FillInsertRow,
    /// The rows of the table were replaced, and its header cells may be in
    /// another order: the `ref` of the table and of its `autoFilter`, and the
    /// `tableColumn`s in the order of the header cells, each with its `id` and
    /// all it holds. The conditions of the filter and every `sortState` are
    /// removed, since the rows they hid or sorted are gone; what a
    /// `filterColumn` says of the button of its column (`hiddenButton`,
    /// `showButton`) is kept, at the new position of the column. `insertRow` is
    /// removed. For a table that is
    /// [`reorderable`](super::ExistingTable::reorderable).
    Replace {
        /// The new `ref`.
        range: CellRange,
        /// For each column of `range`, from the left, the position the column
        /// had, from 0: each position once, as
        /// [`column_order`](super::ExistingTable::column_order) gives them.
        order: Vec<usize>,
    },
}

impl TableEdit {
    /// Hands `edit` the rewriter of the part, which reads it under the XML limits
    /// of `limits`. Call it after
    /// [`StructureEdit::apply`](crate::structure::StructureEdit::apply), as
    /// [`PackageEdit::replace`] says.
    ///
    /// # Errors
    ///
    /// [`WriteError::PartMissing`] when the part is not in `edit`.
    pub fn apply<R: Read + Seek>(
        self,
        edit: &mut PackageEdit<'_, R>,
        limits: &WriteLimits,
    ) -> Result<(), WriteError> {
        let rewriter = TableRewriter::new(self.change, limits.xml);
        edit.replace(&self.part, Box::new(rewriter))
    }
}
