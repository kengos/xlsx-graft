//! [`TableNames`]: the names of the tables of the workbook, found letter case
//! aside, and `add_table_name`, which adds the name of a table of a sheet.

use super::StructureEdit;
use super::state::State;
use crate::structure::model::Table;
use crate::structure::{StructureError, TableNameError, check_defined_name};
use std::collections::BTreeMap;
use xlsx_graft_cell::unescaped;

/// The names and the display names of the tables, their `_xHHHH_` escapes
/// undone, by their form in lower case: a call finds one without a look at
/// the others.
pub(super) struct TableNames {
    by_folded: BTreeMap<String, TableName>,
}

/// The name of a table.
struct TableName {
    /// As the table has it.
    name: String,
    /// The key of the sheet a table was added to; `None` for a table of the
    /// workbook that was opened, whose name stays taken when its sheet is
    /// deleted.
    sheet: Option<usize>,
}

impl TableNames {
    /// The names of `tables`; of two that differ in letter case alone, the
    /// first.
    pub(super) fn new(tables: &[Table]) -> Self {
        let mut by_folded = BTreeMap::new();
        let names = tables
            .iter()
            .flat_map(|table| [table.name(), table.display_name()]);
        for name in names.flatten().map(unescaped) {
            let entry = by_folded.entry(name.to_lowercase());
            entry.or_insert(TableName { name, sheet: None });
        }
        Self { by_folded }
    }

    /// The name of a table that is `name`, letter case aside, as the table
    /// has it.
    pub(super) fn find(&self, name: &str) -> Option<&str> {
        let found = self.by_folded.get(&name.to_lowercase())?;
        Some(&found.name)
    }

    /// Frees the names of the tables added to the sheet `key`, which is
    /// deleted.
    pub(super) fn free(&mut self, key: usize) {
        self.by_folded.retain(|_, table| table.sheet != Some(key));
    }
}

impl StructureEdit<'_> {
    /// Takes the name `name` for a table that the caller adds to the sheet
    /// `sheet` (letter case aside) with
    /// [`TableParts::add`](crate::table::TableParts::add). No table added
    /// after it may have the name, and [`set_defined_name`](Self::set_defined_name)
    /// refuses it as the name of a table. It follows the sheet when the sheet
    /// is renamed or moved, and [`delete_sheet`](Self::delete_sheet) frees it;
    /// the name of a table of the workbook that was opened stays taken when its
    /// sheet is deleted.
    ///
    /// # Errors
    ///
    /// [`TableNameError::SheetMissing`]; [`TableNameError::Invalid`] for a name
    /// that is no defined name of the workbook ([`check_defined_name`]); and
    /// [`TableNameError::Taken`] when a table, or a defined name of the workbook
    /// or of any sheet, has it, letter case aside.
    pub fn add_table_name(&mut self, sheet: &str, name: &str) -> Result<(), TableNameError> {
        self.state.add_table_name(sheet, name)
    }
}

impl State<'_> {
    /// As [`StructureEdit::add_table_name`] says.
    fn add_table_name(&mut self, sheet: &str, name: &str) -> Result<(), TableNameError> {
        let missing = |_| TableNameError::SheetMissing {
            name: sheet.to_owned(),
        };
        let key = self.find_sheet(sheet).map_err(missing)?.1.key;
        if let Err(StructureError::DefinedNameInvalid { name, reason }) =
            check_defined_name(name, false, None)
        {
            return Err(TableNameError::Invalid { name, reason });
        }
        let folded = name.to_lowercase();
        let defined = || {
            let entry = self.names.iter().find(|entry| *entry.folded == *folded)?;
            Some(unescaped(&entry.written))
        };
        let other = self.tables.find(name).map(str::to_owned);
        if let Some(other) = other.or_else(defined) {
            return Err(TableNameError::Taken {
                name: name.to_owned(),
                other,
            });
        }
        let added = TableName {
            name: name.to_owned(),
            sheet: Some(key),
        };
        self.tables.by_folded.insert(folded, added);
        Ok(())
    }
}
