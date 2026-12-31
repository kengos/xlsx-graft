//! [`add_tables`]: the parts of the tables added, given to the package edit
//! before the worksheets that name them are written.

use crate::write::stop::Stop;
use crate::write::tables::{Home, TableToAdd};
use std::io::{Read, Seek};
use xlsx_graft_write::PackageEdit;
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::structure::StructureReport;
use xlsx_graft_write::table::TableParts;

/// Adds the part of each of `tables`, in their order, to `edit`, numbered by
/// `parts`, and gives the `Id` of its relationship to the worksheet of its
/// home: the worksheet of a sheet the session added, whose part `report`
/// says, or one of `sheet_edits`, which are not applied yet.
///
/// # Errors
///
/// The error of adding a part; an `io` failure when the sheet of a table is
/// not one the session added, or its edit is not one of `sheet_edits`.
pub(super) fn add_tables<R: Read + Seek>(
    tables: Vec<TableToAdd>,
    mut parts: TableParts,
    report: &StructureReport,
    sheet_edits: &mut [SheetEdit],
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), Stop> {
    for TableToAdd { placed, home } in tables {
        let missing = || {
            Stop::io(format!(
                "the sheet of table {} is missing",
                placed.table.name
            ))
        };
        match home {
            Home::Added { name, sheet } => {
                let mut added = report.added_sheets().iter();
                let found = added.find(|added| added.name() == name);
                let part = found.ok_or_else(missing)?.part();
                let id = parts.add(edit, part, placed.table)?;
                sheet.borrow_mut().table_parts.push(id);
            }
            Home::Existing { part, edit: at } => {
                let sheet = sheet_edits.get_mut(at).ok_or_else(missing)?;
                sheet.add_table_parts([parts.add(edit, &part, placed.table)?]);
            }
        }
    }
    Ok(())
}
