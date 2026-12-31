//! The tables this edit adds, as far as the workbook's names go: the names
//! they take, and what [`TableParts`] needs to number their parts.

use super::StructureEdit;
use super::state::State;
use crate::structure::StructureError;
use crate::structure::names::defined_name_fault;
use crate::table::TableParts;
use xlsx_graft_cell::unescaped;

/// The name of a table this edit adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AddedTable {
    /// Its name, as the caller gave it.
    pub(super) name: String,
    /// The `SheetEntry::key` of its sheet.
    pub(super) sheet: usize,
}

impl State<'_> {
    /// The name of the table that `folded`, a name in lower case, is the name
    /// of: a table of the workbook that was opened, or one this edit added.
    pub(super) fn table_named(&self, folded: &str) -> Option<&str> {
        let opened = self.tables.get(folded).map(String::as_str);
        opened.or_else(|| Some(self.added_tables.get(folded)?.name.as_str()))
    }

    /// Notes the name of a table added to the sheet `sheet`.
    fn add_table_name(&mut self, sheet: &str, name: &str) -> Result<(), StructureError> {
        let (_, found) = self.find_sheet(sheet)?;
        let sheet = found.key;
        if let Some(reason) = defined_name_fault(name, false) {
            return Err(StructureError::TableNameInvalid {
                name: name.to_owned(),
                reason,
            });
        }
        let folded = name.to_lowercase();
        let defined = || self.names.iter().find(|entry| entry.folded == folded);
        let other = (self.table_named(&folded).map(str::to_owned))
            .or_else(|| defined().map(|entry| unescaped(&entry.written)));
        if let Some(other) = other {
            return Err(StructureError::TableNameTaken {
                name: name.to_owned(),
                other,
            });
        }
        let name = name.to_owned();
        self.added_tables.insert(folded, AddedTable { name, sheet });
        Ok(())
    }
}

impl StructureEdit<'_> {
    /// Takes the name `name` for a table added to the sheet `sheet` (letter
    /// case aside), so that no other table and no defined name gets it. A
    /// delete of the sheet gives the name back; the names of the tables of the
    /// opened workbook stay taken when their sheet is deleted.
    ///
    /// The part of the table is added by [`TableParts::add`].
    ///
    /// # Errors
    ///
    /// - [`StructureError::SheetMissing`];
    /// - [`StructureError::TableNameInvalid`] for a name that breaks a rule of
    ///   a defined name scoped to the workbook
    ///   ([`check_defined_name`](crate::structure::check_defined_name));
    /// - [`StructureError::TableNameTaken`] when a table of the workbook, or a
    ///   defined name of any scope, has the name, letter case aside.
    ///
    /// Nothing changes when an error is returned.
    pub fn add_table_name(&mut self, sheet: &str, name: &str) -> Result<(), StructureError> {
        self.state.add_table_name(sheet, name)
    }

    /// What numbers the parts of the tables an edit adds: take it before
    /// [`apply`](Self::apply), which consumes this, and give it the tables
    /// after `apply`, when the sheets added have their parts.
    #[must_use]
    pub fn table_parts(&self) -> TableParts {
        let snapshot = &self.snapshot;
        let folder = (snapshot.workbook_name.as_str().rsplit_once('/')).map_or("", |(dir, _)| dir);
        let ids = snapshot
            .workbook
            .tables()
            .iter()
            .filter_map(|table| table.id());
        TableParts::new(
            folder,
            snapshot.taken.clone(),
            ids.collect(),
            snapshot.workbook.strict(),
        )
    }
}
