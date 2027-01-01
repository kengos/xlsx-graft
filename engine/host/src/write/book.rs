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
mod asked;
mod content;
mod existing;
mod refusal;
mod run;
mod saved;

use super::added::AddedSheet;
use super::arrays::DynamicArrays;
use super::existing::ExistingSheet;
use super::fields::OpFault;
use super::row_stream::Maker;
use super::sheet_op::SheetOp;
use super::spools::Spools;
use super::stop::Stop;
use super::totals::Totals;
use added_sheets::AddedSheets;
use refusal::Refusal;
pub(super) use saved::{CellLines, Edits, Saved, SheetPlace, SheetTable, SheetWithNotes, Written};
use std::collections::BTreeMap;
use std::io::{Read, Seek};
use std::rc::Rc;
use xlsx_graft_diagnostics::{Diagnostics, OpReason, OpRefusal};
use xlsx_graft_package::Package;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::SheetFormat;
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::table::SharedTables;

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
    /// the sheets opened. A sheet that an `appendRows` or `replaceRows` op
    /// wrote rows to also holds the writer of its rows.
    existing: BTreeMap<usize, ExistingSheet<'s>>,
    /// The table parts of the workbook that more than one worksheet targets, read
    /// once for the session.
    shared: Rc<SharedTables>,
    /// The scratch storage the rows of each sheet added are deflated into.
    spools: Spools<'s>,
    /// The targets name an application other than Excel, which may show the
    /// cached value of a formula as it is: the formulas are not given one,
    /// and the cached values of the formula cells of the worksheets the
    /// workbook had, and of the cells inside the ranges of their array
    /// formulas, are removed.
    other_apps: bool,
    /// An op wrote a formula, or a value to a worksheet the workbook had, so
    /// the workbook is calculated again when it is
    /// opened.
    recalculated: bool,
    /// The metadata the dynamic array formulas refer to.
    arrays: DynamicArrays,
    /// What the sheets added hold in all, which the session limits.
    totals: Totals,
}

impl<'s, R: Read + Seek> Book<'s, R> {
    /// The workbook `package`, which is the built-in blank one when `created`;
    /// each sheet added has the `format` given (the worksheets of a created
    /// workbook have the row height `create` says). The rows of the sheets
    /// added are deflated into `spools`. `other_apps` says the targets name an
    /// application other than Excel.
    pub(super) fn new(
        package: Package<R>,
        created: bool,
        format: Option<SheetFormat>,
        other_apps: bool,
        spools: Spools<'s>,
    ) -> Self {
        Self {
            shared: Rc::new(SharedTables::of(&package)),
            package,
            structure: None,
            placeholder: created,
            format,
            added: AddedSheets::default(),
            existing: BTreeMap::new(),
            spools,
            totals: Totals::default(),
            other_apps,
            recalculated: false,
            arrays: DynamicArrays::default(),
        }
    }

    /// Makes the saved workbook calculate its formulas when it is opened (the
    /// formulas written have no cached value, or the one the op gave). When
    /// the targets name another application than Excel, the application the
    /// workbook says wrote it is `xlsx-graft` too, and the worksheets the
    /// workbook had have the cached values of their formula cells, and of
    /// the cells inside the ranges of their array formulas, removed when it
    /// is saved. `self.structure` is `Some` when this method is called:
    /// `content` opens it before an op writes a formula.
    fn recalculate(&mut self) {
        let other_apps = self.other_apps;
        self.structure.iter_mut().for_each(|edit| {
            edit.recalculate_on_load();
            if other_apps {
                edit.set_application();
            }
        });
        self.recalculated = true;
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
