//! The ops for a sheet the workbook had, as the [`Book`] applies them: the
//! sheet is found by its name among the sheets of the workbook, refused when
//! the op is not for it, opened as an [`ExistingSheet`] by the first op that
//! changes it, and given the op.

use super::super::content_op::ContentOp;
use super::super::existing::{ExistingSheet, refusal};
use super::super::op_run::Run;
use super::super::stop::Stop;
use super::Book;
use std::collections::btree_map::Entry;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::structure::model::SheetKind;

impl<R: Read + Seek> Book<'_, R> {
    /// Applies the content op of line `line`, named `name`, to the sheet
    /// `target.0` of the workbook, which the session did not add; `target.1`
    /// is the op.
    ///
    /// # Errors
    ///
    /// `sheet_missing` for a name that is no sheet of the workbook;
    /// `rows_on_existing_sheet`, `not_worksheet` and `sheet_not_added` for the
    /// ops the sheet refuses (in that order of what is checked), the refusals
    /// of the ops that change the layout, and the failure to read the part.
    pub(super) fn existing_content(
        &mut self,
        line: u64,
        name: &str,
        target: (&str, ContentOp),
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), Stop> {
        let (sheet, op) = target;
        let found = (self.structure.as_ref()).and_then(|edit| edit.sheet_part(sheet));
        let Some((index, kind)) = found else {
            return Err(Stop::refused(
                line,
                name,
                "/sheet",
                OpRefusal::SheetMissing,
                "",
            ));
        };
        if let Some((pointer, reason)) = refusal(&op, kind == SheetKind::Worksheet) {
            return Err(Stop::refused(line, name, pointer, reason, ""));
        }
        let existing = match self.existing.entry(index) {
            Entry::Occupied(occupied) => occupied.into_mut(),
            Entry::Vacant(vacant) => {
                let part = self
                    .package
                    .parts()
                    .get(index)
                    .map(|part| part.name().clone());
                let missing = Stop::io(format!("the part {index} of the package is missing"));
                let part = part.ok_or(missing)?;
                let opened = SheetEdit::open(&mut self.package, &part, limits, diagnostics);
                let opened = opened.map_err(Stop::from)?.ok_or(Stop::Closed)?;
                vacant.insert(ExistingSheet::new(opened))
            }
        };
        let run = Run {
            line,
            op: name,
            cuts: Vec::new(),
        };
        existing.apply(&run, op, &mut self.totals)
    }
}
