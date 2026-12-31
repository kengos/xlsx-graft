//! `table_parts`: what the table parts to add need to know of the workbook.

use super::StructureEdit;
use crate::table::TableParts;

impl StructureEdit<'_> {
    /// A [`TableParts`] that adds table parts to the edit
    /// [`apply`](Self::apply) writes to: it holds the names of the parts and
    /// the `id`s of the tables of the workbook that was opened. The caller
    /// makes it before `apply`, which takes the structure edit, and adds the
    /// parts after, when the sheets added have theirs.
    #[must_use]
    pub fn table_parts(&self) -> TableParts {
        let snapshot = &self.snapshot;
        let folder = (snapshot.workbook_name.as_str().rsplit_once('/')).map_or("", |(dir, _)| dir);
        let ids = snapshot.workbook.tables().iter();
        let ids = ids.filter_map(|table| table.id()).collect();
        TableParts::new(folder, self.strict(), snapshot.taken.clone(), ids)
    }
}
