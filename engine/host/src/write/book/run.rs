//! Carrying out a sheet op on the [`StructureEdit`] of a [`Book`](super::Book):
//! the op itself, and the first `addSheet` of a created workbook, which
//! replaces the built-in sheet.

use super::super::sheet_op::SheetOp;
use xlsx_graft_write::PartWriter;
use xlsx_graft_write::blank::SHEET;
use xlsx_graft_write::sheet::{NewWorksheet, SheetFormat};
use xlsx_graft_write::structure::{StructureEdit, StructureError, check_sheet_name};

/// The name the built-in sheet `Sheet1` is renamed to before it is deleted,
/// when the first `addSheet` of a created workbook names its sheet `Sheet1`
/// (letter case aside).
const BUILT_IN_RENAMED_TO: &str = "Sheet2";

/// Carries out the op `op` on `edit`.
pub(super) fn run(
    edit: &mut StructureEdit<'static>,
    op: &SheetOp,
    format: Option<SheetFormat>,
) -> Result<(), StructureError> {
    match op {
        SheetOp::Add { name, position } => {
            let content = worksheet(edit, format);
            edit.add_sheet(name, position.map(index), content)
        }
        SheetOp::Rename { sheet, name } => edit.rename_sheet(sheet, name),
        SheetOp::Delete { sheet } => edit.delete_sheet(sheet),
        SheetOp::Move { sheet, position } => edit.move_sheet(sheet, index(*position)),
        SheetOp::SetState { sheet, state } => edit.set_sheet_state(sheet, *state),
        SheetOp::Activate { sheet } => edit.set_active_sheet(sheet),
        SheetOp::SetName {
            name,
            formula,
            scope,
        } => edit.set_defined_name(name, scope.as_deref(), formula),
        SheetOp::RemoveName { name, scope } => edit.remove_defined_name(name, scope.as_deref()),
    }
}

/// The first `addSheet` of a created workbook: the sheet is added and the
/// built-in sheet is deleted, as the create procedure of the built-in
/// workbook says.
pub(super) fn replace_built_in(
    edit: &mut StructureEdit<'static>,
    name: &str,
    format: Option<SheetFormat>,
) -> Result<(), StructureError> {
    let taken = check_sheet_name(name, [SHEET]);
    let built_in = if matches!(taken, Err(StructureError::SheetNameTaken { .. })) {
        edit.rename_sheet(SHEET, BUILT_IN_RENAMED_TO)?;
        BUILT_IN_RENAMED_TO
    } else {
        SHEET
    };
    let content = worksheet(edit, format);
    edit.add_sheet(name, None, content)?;
    edit.delete_sheet(built_in)
}

/// The worksheet of a sheet added, when `format` gives it a `sheetFormatPr`;
/// else the empty one the workbook makes.
fn worksheet(
    edit: &StructureEdit<'static>,
    format: Option<SheetFormat>,
) -> Option<Box<dyn PartWriter>> {
    format.map(|format| {
        let mut sheet = NewWorksheet::new(edit.strict());
        sheet.format = Some(format);
        Box::new(sheet) as Box<dyn PartWriter>
    })
}

/// The position counted from 0 of a position counted from 1.
fn index(position: u64) -> usize {
    usize::try_from(position.saturating_sub(1)).unwrap_or(usize::MAX)
}
