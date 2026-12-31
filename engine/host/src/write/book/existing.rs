//! The ops for a sheet the workbook had, as the [`Book`] applies them: the
//! sheet is found by its name among the sheets of the workbook, refused when
//! the op is not for it, opened as an [`ExistingSheet`] by the first op that
//! changes it, and given the op, with the style names and dynamic array
//! numbers of the op resolved as for a sheet the session added.

use super::super::content_op::ContentOp;
use super::super::existing::{ExistingOp, ExistingSheet, accepted, overlay_of};
use super::super::op_run::Run;
use super::super::row_stream::Maker;
use super::super::stop::Stop;
use super::super::styles::{Styles, styled};
use super::super::styles_part::Open;
use super::Book;
use std::collections::btree_map::Entry;
use std::io::{Read, Seek};
use xlsx_graft_cell::DateSystem;
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::structure::model::SheetKind;

impl<'s, R: Read + Seek> Book<'s, R> {
    /// Applies the content op `target.1` to the sheet `target.0` of the
    /// workbook, which the session did not add; `run` holds the op's line and
    /// name.
    ///
    /// # Errors
    ///
    /// `sheet_missing` for a name that is no sheet of the workbook;
    /// `rows_on_existing_sheet` and `not_worksheet` for the ops the sheet
    /// refuses (checked in that order); `relationships_unknown` for an
    /// `addTable` op on a sheet whose relationships were not all read; the
    /// refusals of the ops that change the layout, write a cell or write rows,
    /// and the failure to read the part.
    pub(super) fn existing_content(
        &mut self,
        run: &mut Run<'_>,
        target: (&str, ContentOp),
        styles: &mut Styles,
        strict: bool,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), Stop> {
        let (sheet, op) = target;
        let structure = self.structure.as_ref();
        let found = structure.and_then(|edit| edit.sheet_part(sheet));
        let system = structure.map_or(DateSystem::Compatibility1900, StructureEdit::date_system);
        let Some((index, kind)) = found else {
            let missing = OpRefusal::SheetMissing;
            return Err(Stop::refused(run.line, run.op, "/sheet", missing, ""));
        };
        let op = match accepted(op, kind == SheetKind::Worksheet) {
            Ok(op) => op,
            Err((pointer, reason)) => {
                return Err(Stop::refused(run.line, run.op, pointer, reason, ""));
            }
        };
        if matches!(op, ExistingOp::AddTable(_)) {
            self.relationships_known(run, index)?;
        }
        let existing = match self.existing.entry(index) {
            Entry::Occupied(occupied) => occupied.into_mut(),
            Entry::Vacant(vacant) => {
                let package = &mut self.package;
                let maker = Maker::new(self.spools.clone(), limits.part_spill_bytes, system);
                let made = (system, maker);
                let opened = ExistingSheet::open(package, index, limits, diagnostics, made);
                vacant.insert(opened?)
            }
        };
        let overlay = overlay_of(&op, styles);
        let open = Open {
            package: &mut self.package,
            strict,
            limits,
            diagnostics,
            line: run.line,
            op: run.op,
        };
        let results = !self.other_apps;
        let resolved = (styles, &mut self.arrays);
        styled(resolved, open, results, |lookups| {
            let reading = (lookups, overlay.as_ref());
            existing.apply(run, op, reading, &mut self.totals)
        })
    }

    /// Checks that the relationships of the part `index` were all read, for
    /// the op `run`, which adds one.
    ///
    /// # Errors
    ///
    /// `relationships_unknown` at `/sheet`, with the name of the Relationships
    /// part of the sheet as the hint.
    fn relationships_known(&self, run: &Run<'_>, index: usize) -> Result<(), Stop> {
        let parts = self.package.parts().get(index).into_iter();
        parts
            .filter(|part| !part.relationships_known())
            .try_for_each(|part| {
                let (reason, rels) = (
                    OpRefusal::RelationshipsUnknown,
                    part.name().relationships_part(),
                );
                Err(Stop::refused(
                    run.line,
                    run.op,
                    "/sheet",
                    reason,
                    rels.as_str(),
                ))
            })
    }
}
