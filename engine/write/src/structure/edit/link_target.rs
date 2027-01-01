//! What a link inside the workbook goes to: a sheet, followed by its
//! [`SheetKey`] through renames and moves, the `location` of a range on it, and
//! whether a defined name is there.

use super::StructureEdit;
use super::state::Scope;
use crate::sheet::CellRange;
use crate::structure::{StructureError, sheet_prefix};
use std::collections::HashMap;

/// The identity of a sheet in a [`StructureEdit`]: it stays that of the sheet
/// when the sheet is renamed or moved, and is never given to another sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SheetKey(usize);

impl StructureEdit<'_> {
    /// The key of the sheet `name` (letter case aside), for a link to it.
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`], and
    /// [`StructureError::SheetNameInvalid`] with
    /// [`SheetNameFault::Character`](crate::structure::SheetNameFault::Character)
    /// when the name the workbook gives the sheet holds one of `[ ] : * ? / \`,
    /// so that no reference can name the sheet.
    pub fn sheet_key(&self, name: &str) -> Result<SheetKey, StructureError> {
        let entry = self.state.find_referable(name)?;
        Ok(SheetKey(entry.key))
    }

    /// The name the sheet of `key` has now, `None` once the sheet was deleted.
    #[must_use]
    pub fn sheet_name(&self, key: SheetKey) -> Option<&str> {
        let mut sheets = self.state.sheets.iter();
        let sheet = sheets.find(|sheet| sheet.key == key.0)?;
        Some(&sheet.name)
    }

    /// The name each sheet has now, by its key, for many links at once. A sheet
    /// that was deleted is not in it.
    #[must_use]
    pub fn names_by_key(&self) -> HashMap<SheetKey, &str> {
        let sheets = self.state.sheets.iter();
        sheets
            .map(|sheet| (SheetKey(sheet.key), sheet.name.as_str()))
            .collect()
    }

    /// Whether the workbook has the defined name `name` (letter case aside) that
    /// a link on the sheet `sheet` can go to: one scoped to the workbook, or to
    /// that sheet. The name of a table is not a defined name.
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`] for `sheet`.
    pub fn has_defined_name(&self, name: &str, sheet: &str) -> Result<bool, StructureError> {
        let (_, entry) = self.state.find_sheet(sheet)?;
        let own = Scope::Sheet(entry.key);
        Ok(self.state.has_name(name, [Scope::Book, own]))
    }
}

/// The `location` of a link to `range` on the sheet `sheet`, as Excel writes it
/// (`Report!B2`, `'My Data'!A1:B2`), before any escape.
#[must_use]
pub fn link_location(sheet: &str, range: CellRange) -> String {
    format!("{}!{}", sheet_prefix(sheet, None), range.reference())
}
