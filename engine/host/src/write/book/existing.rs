//! The ops for a sheet the workbook had, as the [`Book`] applies them: the
//! sheet is found by its name among the sheets of the workbook, refused when
//! the op is not for it, opened as an [`ExistingSheet`] by the first op that
//! changes it, and given the op, with the style names and dynamic array
//! numbers of the op resolved as for a sheet the session added.

use super::super::content_op::ContentOp;
use super::super::existing::{ExistingOp, ExistingSheet, accepted, overlay_of};
use super::super::links::resolved;
use super::super::op_run::Run;
use super::super::row_stream::Maker;
use super::super::stop::Stop;
use super::super::styles::{Styles, styled};
use super::super::styles_part::Open;
use super::Book;
use std::collections::btree_map::Entry;
use std::io::{Read, Seek};
use std::rc::Rc;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::Package;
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
    /// refuses (checked in that order), `note_in_strict` for a `note` op of a
    /// Strict workbook, the refusals of [`resolved`] for a `hyperlink` op,
    /// `relationships_unknown` for an `addTable` or a `note` op, and for a
    /// `hyperlink` op that adds or may leave out a relationship, on a sheet whose
    /// relationships are not all known, `notes_unsupported` for a `note` op of a
    /// sheet whose notes do not take one, the refusals of the ops that change the
    /// layout, write a cell or write rows, and the failure to read the part.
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
        let op = match accepted(op, (kind == SheetKind::Worksheet, strict), |link| {
            resolved(link, sheet, structure)
        }) {
            Ok(op) => op,
            Err((pointer, reason, hint)) => {
                return Err(Stop::refused(run.line, run.op, pointer, reason, hint));
            }
        };
        let adds = match &op {
            ExistingOp::AddTable(_) | ExistingOp::Note(_) => true,
            ExistingOp::Hyperlink(link) => link.is_external(),
            _ => false,
        };
        if adds {
            relationships_known(&self.package, index, run)?;
        }
        let existing = match self.existing.entry(index) {
            Entry::Occupied(occupied) => occupied.into_mut(),
            Entry::Vacant(vacant) => {
                let package = &mut self.package;
                let maker = Maker::new(self.spools.clone(), limits.part_spill_bytes, system);
                let made = (system, maker, Rc::clone(&self.shared));
                let opened = ExistingSheet::open(package, index, limits, diagnostics, made);
                vacant.insert(opened?)
            }
        };
        if let ExistingOp::Hyperlink(link) = &op
            && existing.replaces_relationship(link.range)
        {
            relationships_known(&self.package, index, run)?;
        }
        if matches!(op, ExistingOp::Note(_)) {
            existing.read_notes(run, &mut self.package)?;
        }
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
}

/// Refuses the op `run`, which adds a relationship to the part `index` of
/// `package` or leaves one out, when the relationships of the part are not all
/// known: the `Id` of a new one could be that of one that was not read.
///
/// # Errors
///
/// `relationships_unknown` at `/sheet`, with the name of the Relationships part
/// of the part as the hint.
fn relationships_known<R: Read + Seek>(
    package: &Package<R>,
    index: usize,
    run: &Run<'_>,
) -> Result<(), Stop> {
    let part = package.parts().get(index);
    let Some(unknown) = part.filter(|part| !part.relationships_known()) else {
        return Ok(());
    };
    let reason = OpRefusal::RelationshipsUnknown;
    let hint = unknown.name().relationships_part().to_string();
    Err(Stop::refused(run.line, run.op, "/sheet", reason, &hint))
}
