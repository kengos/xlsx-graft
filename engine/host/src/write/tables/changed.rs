//! [`ChangedTables`]: the table parts of the workbook that the rows of a sheet
//! changed already. A malformed workbook has one table part as the target of two
//! worksheets, and only the first of them to be saved changes it: the range and
//! the columns the second would give are of a part that is no longer as it was read.

use std::collections::HashSet;
use xlsx_graft_package::PartName;
use xlsx_graft_write::table::TableEdit;

/// The parts of the tables that a [`TableEdit`] was made for.
#[derive(Default)]
pub(in super::super) struct ChangedTables {
    /// The [`PartName::key`] of each: two spellings of a name are one part.
    keys: HashSet<String>,
}

impl ChangedTables {
    /// Takes in the parts of `edits`.
    pub(in super::super) fn add(&mut self, edits: &[TableEdit]) {
        let keys = edits.iter().map(|edit| edit.part.key().to_owned());
        self.keys.extend(keys);
    }

    /// Whether an edit was made for `part`.
    pub(in super::super) fn has(&self, part: &PartName) -> bool {
        self.keys.contains(part.key())
    }
}

#[cfg(test)]
mod tests;
