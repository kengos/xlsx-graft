//! `set_filter_name`: the defined name Excel keeps the range of a sheet's
//! filter in, `_xlnm._FilterDatabase` scoped to the sheet.

use super::StructureEdit;
use super::state::{Scope, State};
use crate::sheet::CellRange;
use crate::structure::names::has_forbidden;
use crate::structure::{SheetNameFault, StructureError, sheet_prefix};
use xlsx_graft_cell::CellRef;

/// The name Excel keeps the range of a sheet's filter in, scoped to the sheet
/// (ECMA-376-1:2016 §18.2.5).
pub(super) const FILTER_NAME: &str = "_xlnm._FilterDatabase";

/// The formula of `range` on the sheet `sheet`, its cells absolute:
/// `Report!$A$1:$D$10`.
fn absolute(sheet: &str, range: CellRange) -> String {
    let cell = |cell: CellRef| {
        let text = cell.to_string();
        let letters = text.trim_end_matches(|c: char| c.is_ascii_digit());
        format!("${letters}${}", cell.row())
    };
    let prefix = sheet_prefix(sheet, None);
    format!("{prefix}!{}:{}", cell(range.first()), cell(range.last()))
}

impl StructureEdit<'_> {
    /// Sets the defined name `_xlnm._FilterDatabase` of the sheet `sheet`
    /// (letter case aside), which Excel keeps the range of the sheet's filter
    /// in, to `range` on the sheet (`Report!$A$1:$D$10`), written with
    /// `hidden="1"`; `None` removes it, and changes nothing when the sheet has
    /// none. It follows the sheet as the names of
    /// [`set_defined_name`](Self::set_defined_name) do, and the last call on
    /// the name decides what is written. The filter itself is in the worksheet
    /// ([`NewWorksheet::auto_filter`](crate::sheet::NewWorksheet::auto_filter),
    /// [`SheetEdit::set_auto_filter`](crate::sheet::SheetEdit::set_auto_filter)).
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`], and for a range:
    ///
    /// - [`StructureError::SheetNameInvalid`] with
    ///   [`SheetNameFault::Character`] when the name the workbook gives the
    ///   sheet holds one of `[ ] : * ? / \`, so that no formula can name the
    ///   sheet. A name that breaks another rule is taken;
    /// - [`StructureError::DefinedNameTable`] when a table has the name, letter
    ///   case aside;
    /// - [`StructureError::DefinedNamesTooMany`] for a name to add when the
    ///   workbook has the most it can.
    pub fn set_filter_name(
        &mut self,
        sheet: &str,
        range: Option<CellRange>,
    ) -> Result<(), StructureError> {
        self.state.set_filter_name(sheet, range)
    }
}

impl State<'_> {
    /// Sets the defined name `_xlnm._FilterDatabase` of the sheet `sheet` to
    /// `range` on the sheet, or removes it when `range` is `None` (nothing
    /// changes when the sheet has none). A range is refused when a table has
    /// the name, which Excel gives none, but a workbook may hold any name.
    fn set_filter_name(
        &mut self,
        sheet: &str,
        range: Option<CellRange>,
    ) -> Result<(), StructureError> {
        let (_, entry) = self.find_sheet(sheet)?;
        let scope = Scope::Sheet(entry.key);
        match range {
            Some(range) => {
                if has_forbidden(&entry.name) {
                    return Err(StructureError::SheetNameInvalid {
                        name: entry.name.clone(),
                        reason: SheetNameFault::Character,
                    });
                }
                if let Some(table) = self.tables.find(FILTER_NAME) {
                    return Err(StructureError::DefinedNameTable {
                        name: FILTER_NAME.to_owned(),
                        table: table.to_owned(),
                    });
                }
                let formula = absolute(&entry.name, range);
                self.put_name(FILTER_NAME, FILTER_NAME, scope, &formula)
            }
            None => {
                self.drop_names(FILTER_NAME, scope);
                Ok(())
            }
        }
    }
}
