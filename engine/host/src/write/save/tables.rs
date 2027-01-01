//! The parts of the tables that `addTable` ops added, each linked to the
//! worksheet of its sheet, once the sheet ops are applied and the sheets added
//! have their parts.

use super::super::book::{SheetPlace, SheetTable};
use super::super::stop::Stop;
use std::collections::HashMap;
use std::io::{Read, Seek};
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::table::TableParts;
use xlsx_graft_write::{PackageEdit, WriteError};

/// The part of each sheet the session added, by the name of the sheet.
pub(super) type AddedParts = HashMap<String, PartName>;

/// Adds the part of each of `tables` to `edit` with `parts`, in their order,
/// and has its sheet name it: the worksheet of a sheet the session added, whose
/// part is in `added`, or the edit of `sheet_edits` for a worksheet the
/// workbook had.
///
/// # Errors
///
/// `Stop::Failed` for the error of a part added, and for a table with no
/// `parts`: an `addTable` op opens the structure edit that gives them, so a
/// table without one is a mistake of the engine, and it is not left out without
/// a word.
pub(super) fn add_tables<R: Read + Seek>(
    parts: Option<TableParts>,
    tables: Vec<SheetTable>,
    added: &AddedParts,
    sheet_edits: &mut [SheetEdit],
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), Stop> {
    let Some(mut parts) = parts else {
        let missing = "a table cannot be added: no op opened the structure of the workbook";
        let table = tables.first().map(|_| Stop::io(missing.to_owned()));
        return table.map_or(Ok(()), Err);
    };
    for SheetTable { place, table, .. } in tables {
        match place {
            SheetPlace::Added(name, shared) => {
                let part = added.get(&name);
                let part = part.ok_or(WriteError::PartMissing { name })?;
                let id = parts.add(edit, part, table)?;
                shared.borrow_mut().table_parts.push(id);
            }
            SheetPlace::Existing(index, part) => {
                let id = parts.add(edit, &part, table)?;
                let name = part.to_string();
                let sheet = sheet_edits.get_mut(index);
                let sheet = sheet.ok_or(WriteError::PartMissing { name })?;
                sheet.add_table_part(id);
            }
        }
    }
    Ok(())
}
