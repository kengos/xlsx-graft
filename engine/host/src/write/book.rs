//! [`Book`]: the workbook of a session while its ops are applied: the
//! package, and the sheet ops that change it, which are held as a
//! [`StructureEdit`] opened at the first of them and applied to the package
//! when the workbook is saved.
//!
//! A created workbook starts as the built-in blank one, whose one sheet
//! `Sheet1` is not the caller's: until the first `addSheet` adds a sheet and
//! deletes the built-in one, no other sheet op is taken and the workbook is not
//! saved.
//!
//! The sheets the session adds are held in a table by name, each with the
//! rows and the layout the ops write to it; they are finished when the
//! workbook is saved. The worksheets the workbook had that a layout op names
//! are held by the index of their part, each as a `SheetEdit` that is
//! applied after the sheet ops. The ops that write the content of a sheet are
//! in `content.rs`, and those for a sheet the workbook had in `existing.rs`.
//! What is left of the book when the session saves is in `saved.rs`.

mod added_sheets;
mod content;
mod existing;
mod refusal;
mod run;
mod saved;

use super::added::AddedSheet;
use super::existing::ExistingSheet;
use super::fields::OpFault;
use super::row_stream::Maker;
use super::sheet_op::SheetOp;
use super::spools::Spools;
use super::stop::Stop;
use super::totals::Totals;
use added_sheets::AddedSheets;
use refusal::Refusal;
pub(super) use saved::{Edits, Saved};
use std::collections::BTreeMap;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, OpReason, OpRefusal};
use xlsx_graft_package::Package;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::SheetFormat;
use xlsx_graft_write::structure::StructureEdit;

/// The workbook of a session.
pub(super) struct Book<'s, R> {
    package: Package<R>,
    /// The structure edit holding the sheet ops applied so far; opened by the
    /// first sheet op.
    structure: Option<StructureEdit<'static>>,
    /// The workbook was created and has not had its first `addSheet`.
    placeholder: bool,
    /// The `sheetFormatPr` of each sheet added: the one the `default` of
    /// `create` gives, and none for an opened workbook.
    format: Option<SheetFormat>,
    /// The sheets the session added and has not deleted.
    added: AddedSheets<'s>,
    /// The worksheets the workbook had that a layout op named and the session
    /// has not deleted, by the index of their part in `Package::parts`, which
    /// a `renameSheet` or a `moveSheet` does not change. Each one is held
    /// open until the session saves, and the number of them is not limited:
    /// the memory they take grows with the merged ranges (`mergeCells`) of
    /// the sheets opened.
    existing: BTreeMap<usize, ExistingSheet>,
    /// The scratch storage the rows of each sheet added are deflated into.
    spools: Spools<'s>,
    /// What the sheets added hold in all, which the session limits.
    totals: Totals,
}

impl<'s, R: Read + Seek> Book<'s, R> {
    /// The workbook `package`, which is the built-in blank one when `created`;
    /// each sheet added has the `format` given (the worksheets of a created
    /// workbook have the row height `create` says). The rows of the sheets
    /// added are deflated into `spools`.
    pub(super) fn new(
        package: Package<R>,
        created: bool,
        format: Option<SheetFormat>,
        spools: Spools<'s>,
    ) -> Self {
        Self {
            package,
            structure: None,
            placeholder: created,
            format,
            added: AddedSheets::default(),
            existing: BTreeMap::new(),
            spools,
            totals: Totals::default(),
        }
    }

    /// Whether the workbook is the built-in blank one that no `addSheet` has
    /// changed yet.
    pub(super) fn is_placeholder(&self) -> bool {
        self.placeholder
    }

    /// Refuses the op named `op` of line `line` when the workbook was created
    /// and no `addSheet` has added a sheet yet.
    ///
    /// # Errors
    ///
    /// `no_sheet_added` while the workbook is the built-in blank one.
    pub(super) fn require_sheet(&self, line: u64, op: &str) -> Result<(), Stop> {
        if self.placeholder {
            let fault = OpFault::at(OpReason::NoSheetAdded, "/op", "addSheet");
            return Err(Stop::in_op(line, op, fault));
        }
        Ok(())
    }

    /// Applies the op `op` of line `line`.
    pub(super) fn sheet(
        &mut self,
        line: u64,
        op: &SheetOp,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), Stop> {
        if !matches!(op, SheetOp::Add { .. }) {
            self.require_sheet(line, op.name())?;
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
        // The part of a sheet the op deletes, which `sheet_part` no longer finds
        // after the `deleteSheet` is applied.
        let deleted = match op {
            SheetOp::Delete { sheet } => edit.sheet_part(sheet).map(|(part, _)| part),
            _ => None,
        };
        let done = match op {
            SheetOp::Add { name, .. } if placeholder => {
                run::replace_built_in(edit, name, format).map(Some)
            }
            _ => run::run(edit, op, format),
        };
        let made = done.map_err(|error| refuse(refusal::of(error, op)))?;
        self.placeholder = false;
        self.follow(op, made, deleted, limits);
        Ok(())
    }

    /// Makes the table of the sheets added follow the op `op` the workbook
    /// took: an `addSheet` (`made` is the sheet it added) puts a sheet in, a
    /// `renameSheet` gives its name to the sheet that was renamed, and a
    /// `deleteSheet` takes the sheet out (`deleted` is the index of the part
    /// of the sheet if the workbook had it).
    fn follow(
        &mut self,
        op: &SheetOp,
        made: Option<run::Made>,
        deleted: Option<usize>,
        limits: &WriteLimits,
    ) {
        match (op, made) {
            (SheetOp::Add { name, .. }, Some(made)) => {
                let spools = self.spools.clone();
                let maker = Maker::new(spools, limits.part_spill_bytes, made.system);
                self.added.insert(AddedSheet::new(name, made.shared, maker));
            }
            (SheetOp::Rename { sheet, name }, _) => self.added.rename(sheet, name),
            (SheetOp::Delete { sheet }, _) => {
                self.added.remove(sheet, &mut self.totals);
                let removed = deleted.and_then(|part| self.existing.remove(&part));
                removed
                    .iter()
                    .for_each(|sheet| self.totals.remove(sheet.held()));
            }
            _ => {}
        }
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
}

#[cfg(test)]
mod tests;
