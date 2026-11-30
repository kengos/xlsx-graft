//! [`Book`]: the workbook of a session while its ops are applied: the
//! package, and the sheet ops that change it, which are held as a
//! [`StructureEdit`] opened at the first of them and applied to the package
//! when the workbook is saved.
//!
//! A created workbook starts as the built-in blank one, whose one sheet
//! `Sheet1` is not the caller's: until the first `addSheet` adds a sheet and
//! deletes the built-in one, no other sheet op is taken and the workbook is not
//! saved.

mod refusal;

use super::fields::OpFault;
use super::sheet_op::SheetOp;
use super::stop::Stop;
use refusal::Refusal;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, OpReason, OpRefusal};
use xlsx_graft_package::Package;
use xlsx_graft_write::blank::SHEET;
use xlsx_graft_write::sheet::{NewWorksheet, SheetFormat};
use xlsx_graft_write::structure::{StructureEdit, StructureError, check_sheet_name};
use xlsx_graft_write::{PartWriter, WriteLimits};

/// The name the built-in sheet `Sheet1` is renamed to before it is deleted,
/// when the first `addSheet` of a created workbook names its sheet `Sheet1`
/// (letter case aside).
const BUILT_IN_RENAMED_TO: &str = "Sheet2";

/// The workbook of a session.
pub(super) struct Book<R> {
    package: Package<R>,
    /// The structure edit holding the sheet ops applied so far; opened by the
    /// first sheet op.
    structure: Option<StructureEdit<'static>>,
    /// The workbook was created and has not had its first `addSheet`.
    placeholder: bool,
    /// The `sheetFormatPr` of each sheet added: the one the `default` of
    /// `create` gives, and none for an opened workbook.
    format: Option<SheetFormat>,
}

/// What is left of a [`Book`] to write: the package, the sheet ops to apply to
/// it (none when no sheet op ran) and the names of the sheets the workbook has.
pub(super) struct Saved<R> {
    pub(super) package: Package<R>,
    pub(super) structure: Option<StructureEdit<'static>>,
    pub(super) names: Vec<String>,
}

impl<R: Read + Seek> Book<R> {
    /// The workbook `package`, which is the built-in blank one when `created`;
    /// each sheet added has the `format` given (the worksheets of a created
    /// workbook have the row height `create` says).
    pub(super) fn new(package: Package<R>, created: bool, format: Option<SheetFormat>) -> Self {
        Self {
            package,
            structure: None,
            placeholder: created,
            format,
        }
    }

    /// Whether the workbook is the built-in blank one that no `addSheet` has
    /// changed yet.
    pub(super) fn is_placeholder(&self) -> bool {
        self.placeholder
    }

    /// Applies the op `op` of line `line`.
    pub(super) fn sheet(
        &mut self,
        line: u64,
        op: &SheetOp,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), Stop> {
        if self.placeholder && !matches!(op, SheetOp::Add { .. }) {
            let fault = OpFault::at(OpReason::NoSheetAdded, "/op", "addSheet");
            return Err(Stop::in_op(line, op.name(), fault));
        }
        let refuse = |found: Refusal| found.stop(line, op.name());
        let position = op.position();
        if position == Some(0) {
            return Err(refuse(Refusal::new(
                OpRefusal::PositionFromOne,
                "/position",
                "",
            )));
        }
        if self.placeholder && position.is_some_and(|at| at != 1) {
            let found = Refusal::new(OpRefusal::PositionOutOfRange, "/position", "");
            return Err(refuse(Refusal {
                max: Some(1),
                ..found
            }));
        }
        let (placeholder, format) = (self.placeholder, self.format);
        let edit = self.edit(limits, diagnostics)?;
        let done = match op {
            SheetOp::Add { name, .. } if placeholder => replace_built_in(edit, name, format),
            _ => run(edit, op, format),
        };
        done.map_err(|error| refuse(refusal::of(error, op)))?;
        self.placeholder = false;
        Ok(())
    }

    /// The sheet ops' edit, opened now when no op has opened it.
    fn edit(
        &mut self,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<&mut StructureEdit<'static>, Stop> {
        if self.structure.is_none() {
            let opened =
                StructureEdit::open(&mut self.package, limits, diagnostics).map_err(Stop::from)?;
            self.structure = Some(opened.ok_or(Stop::Closed)?);
        }
        self.structure.as_mut().ok_or(Stop::Closed)
    }

    /// What the workbook is when the session saves it.
    pub(super) fn saved(mut self, limits: &WriteLimits) -> Saved<R> {
        let names = match &self.structure {
            Some(edit) => edit.sheet_names().map(str::to_owned).collect(),
            None => names_without_sheet_ops(&mut self.package, limits),
        };
        Saved {
            package: self.package,
            structure: self.structure,
            names,
        }
    }
}

/// The names of the sheets of a workbook no sheet op changed. The findings of
/// `Workbook::read` are pushed into a `Diagnostics` that is dropped: this read
/// only lists the sheet names for the result, and the session does not report
/// the findings of the input workbook. A workbook part that cannot be read
/// gives no names and does not refuse the save.
fn names_without_sheet_ops<R: Read + Seek>(
    package: &mut Package<R>,
    limits: &WriteLimits,
) -> Vec<String> {
    let opened = StructureEdit::open(package, limits, &mut Diagnostics::new());
    let edit = opened.ok().flatten();
    edit.iter()
        .flat_map(StructureEdit::sheet_names)
        .map(str::to_owned)
        .collect()
}

/// Carries out the op `op` on `edit`.
fn run(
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
fn replace_built_in(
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

#[cfg(test)]
mod tests;
