//! Carrying out a sheet op on the [`StructureEdit`] of a [`Book`](super::Book):
//! the op itself, and the first `addSheet` of a created workbook, which
//! replaces the built-in sheet.

use super::super::added::{Shared, SharedSheet};
use super::super::sheet_op::SheetOp;
use std::cell::RefCell;
use std::rc::Rc;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_write::PartWriter;
use xlsx_graft_write::blank::SHEET;
use xlsx_graft_write::sheet::{NewWorksheet, SheetFormat};
use xlsx_graft_write::structure::{StructureEdit, StructureError, check_sheet_name};

/// The name the built-in sheet `Sheet1` is renamed to before it is deleted,
/// when the first `addSheet` of a created workbook names its sheet `Sheet1`
/// (letter case aside).
const BUILT_IN_RENAMED_TO: &str = "Sheet2";

/// A sheet an `addSheet` added: its worksheet, which the workbook writes and
/// the ops that write to the sheet fill, and the date system its dates are
/// counted in.
pub(super) struct Made {
    pub(super) shared: Shared,
    pub(super) system: DateSystem,
}

/// Carries out the op `op` on `edit`. Returns the sheet made when `op` is an
/// `addSheet`.
pub(super) fn run(
    edit: &mut StructureEdit<'static>,
    op: &SheetOp,
    format: Option<SheetFormat>,
) -> Result<Option<Made>, StructureError> {
    match op {
        SheetOp::Add { name, position } => {
            let (content, made) = worksheet(edit, format);
            edit.add_sheet(name, position.map(index), Some(content))?;
            Ok(Some(made))
        }
        SheetOp::Rename { sheet, name } => edit.rename_sheet(sheet, name).map(|()| None),
        SheetOp::Delete { sheet } => edit.delete_sheet(sheet).map(|()| None),
        SheetOp::Move { sheet, position } => {
            edit.move_sheet(sheet, index(*position)).map(|()| None)
        }
        SheetOp::SetState { sheet, state } => edit.set_sheet_state(sheet, *state).map(|()| None),
        SheetOp::Activate { sheet } => edit.set_active_sheet(sheet).map(|()| None),
        SheetOp::SetName {
            name,
            formula,
            scope,
        } => edit
            .set_defined_name(name, scope.as_deref(), formula)
            .map(|()| None),
        SheetOp::RemoveName { name, scope } => edit
            .remove_defined_name(name, scope.as_deref())
            .map(|()| None),
    }
}

/// The first `addSheet` of a created workbook: the sheet is added and the
/// built-in sheet is deleted, as the create procedure of the built-in
/// workbook says.
pub(super) fn replace_built_in(
    edit: &mut StructureEdit<'static>,
    name: &str,
    format: Option<SheetFormat>,
) -> Result<Made, StructureError> {
    let taken = check_sheet_name(name, [SHEET]);
    let built_in = if matches!(taken, Err(StructureError::SheetNameTaken { .. })) {
        edit.rename_sheet(SHEET, BUILT_IN_RENAMED_TO)?;
        BUILT_IN_RENAMED_TO
    } else {
        SHEET
    };
    let (content, made) = worksheet(edit, format);
    edit.add_sheet(name, None, Some(content))?;
    edit.delete_sheet(built_in)?;
    Ok(made)
}

/// The worksheet of a sheet added, with the `sheetFormatPr` `format` gives
/// when it gives one: the part for the workbook to write, and the sheet made,
/// which hold the same worksheet.
fn worksheet(
    edit: &StructureEdit<'static>,
    format: Option<SheetFormat>,
) -> (Box<dyn PartWriter>, Made) {
    let mut sheet = NewWorksheet::new(edit.strict());
    sheet.format = format;
    let shared = Rc::new(RefCell::new(sheet));
    let part = Box::new(SharedSheet(Rc::clone(&shared)));
    let system = edit.date_system();
    (part, Made { shared, system })
}

/// The position counted from 0 of a position counted from 1.
fn index(position: u64) -> usize {
    usize::try_from(position.saturating_sub(1)).unwrap_or(usize::MAX)
}
