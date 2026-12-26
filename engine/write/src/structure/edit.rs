//! [`StructureEdit`]: adds, renames, deletes and moves the sheets of a
//! workbook, hides and shows them, makes one the active sheet, and sets and
//! removes its defined names, rewriting the defined names' formulas and the
//! views' sheet positions to match.
//!
//! [`StructureEdit::open`] reads the workbook through
//! [`Workbook::read`](super::model::Workbook::read) and copies what an edit
//! needs from the package, so the edit holds no borrow of it. Each call then
//! checks its arguments against the state the earlier calls made, returns an
//! error and changes nothing when one is wrong, and otherwise changes the
//! state at once, formulas and view pointers included.
//!
//! - **`state.rs`**: the state: sheets, defined names, views and flags.
//! - **`snapshot.rs`**: what `open` copies from the package.
//! - **`apply.rs`**: `apply`, which writes the state to a `PackageEdit`,
//!   with **`cleanup.rs`** (the parts a delete leaves out),
//!   **`new_sheet.rs`** (an empty worksheet), **`app.rs`** (`docProps/app.xml`
//!   without its sheet lists), **`rewrite.rs`** (the workbook part) and
//!   **`ns.rs`** (the namespaces and types they use).
//! - **`sheets.rs`**: add, rename, delete and move a sheet.
//! - **`names.rs`**: set and remove a defined name.
//! - **`change.rs`**: a rename or a delete of a sheet, as it is applied to a
//!   formula.
//! - **`changes.rs`**: [`SheetChanges`], the renames and deletes given to
//!   what writes the formulas added to worksheets.
//! - **`formula.rs`**: the sheets a defined name's formula names, rewritten
//!   when a sheet is renamed or deleted.
//! - **`parts.rs`**: the formulas of the other parts of the package,
//!   rewritten the same way, and what `apply` leaves as it was
//!   ([`StructureReport`](super::StructureReport)).
//! - **`recalc.rs`**: `recalculate_on_load` and `set_application`, and
//!   [`APPLICATION_NAME`].
//! - **`views.rs`**: the views, pointed at another sheet when theirs is
//!   deleted or hidden.
//! - **`visibility.rs`**: set the visibility of a sheet and make a sheet the
//!   active one.
//! - **`tabs.rs`**: which worksheets' `sheetView`s get `tabSelected` set or
//!   removed.

mod app;
mod apply;
mod change;
mod changes;
mod cleanup;
mod formula;
mod names;
mod new_sheet;
pub(crate) mod ns;
mod parts;
mod recalc;
pub(crate) mod rewrite;
mod sheets;
mod snapshot;
mod state;
mod tabs;
mod views;
mod visibility;

#[cfg(test)]
mod tests;

pub use changes::SheetChanges;
pub use recalc::APPLICATION_NAME;

use super::StructureError;
use super::model::{SheetKind, SheetState, Workbook};
use crate::{PartWriter, WriteError, WriteLimits};
use snapshot::Snapshot;
use state::{Origin, State};
use std::io::{Read, Seek};
use std::rc::Rc;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::Package;

/// A structure edit of one workbook: the sheets added, renamed, deleted
/// and moved and the defined names set and removed, so far.
///
/// A caller that writes formulas into the workbook (a worksheet with a
/// formula in a cell, a defined name) calls
/// [`recalculate_on_load`](Self::recalculate_on_load), since the formulas it
/// writes have no cached value, or a stale one.
pub struct StructureEdit<'r> {
    snapshot: Snapshot,
    state: State<'r>,
}

impl<'r> StructureEdit<'r> {
    /// Opens the workbook of `package` for editing, under the XML limits of
    /// `limits`, pushing each problem found in `diagnostics`. `Ok(None)` when
    /// the workbook cannot be read whole, as
    /// [`Workbook::read`](super::model::Workbook::read) says.
    ///
    /// # Errors
    ///
    /// [`WriteError::Io`] when reading the package fails.
    pub fn open<R: Read + Seek>(
        package: &mut Package<R>,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<Option<Self>, WriteError> {
        let Some(book) = Workbook::read(package, limits, diagnostics)? else {
            return Ok(None);
        };
        let state = State::new(&book);
        let snapshot = Snapshot::read(package, book, limits)?;
        Ok(Some(Self { snapshot, state }))
    }

    /// Whether the workbook opened is in the Strict SpreadsheetML namespace.
    /// Pass this value to [`NewWorksheet::new`](crate::sheet::NewWorksheet::new)
    /// for a worksheet given to [`add_sheet`](Self::add_sheet), so the
    /// worksheet's root has the workbook's namespaces; `add_sheet` does not
    /// check the worksheet's namespaces.
    #[must_use]
    pub fn strict(&self) -> bool {
        self.snapshot.workbook.strict()
    }

    /// The date system the workbook opened counts dates in (see
    /// [`Workbook::date_system`]), which no edit changes.
    #[must_use]
    pub fn date_system(&self) -> DateSystem {
        self.snapshot.workbook.date_system()
    }

    /// The names of the sheets, in the order they are written now (hidden and
    /// very hidden sheets included), as the edits so far left them.
    pub fn sheet_names(&self) -> impl Iterator<Item = &str> {
        self.state.sheets.iter().map(|sheet| sheet.name.as_str())
    }

    /// The index in `Package::parts` of the part of the sheet `name` (letter
    /// case aside) and its kind, for a sheet of the workbook that was opened,
    /// under the name it has now. `None` for a sheet this edit added and for a
    /// name no sheet has.
    #[must_use]
    pub fn sheet_part(&self, name: &str) -> Option<(usize, SheetKind)> {
        let (_, sheet) = self.state.find_sheet(name).ok()?;
        match sheet.origin {
            Origin::Original { part, kind, .. } => Some((part, kind)),
            Origin::Added { .. } => None,
        }
    }

    /// How many renames and deletes the calls so far made.
    /// The number is what
    /// [`DataValidation::added_after`](crate::sheet::DataValidation::added_after)
    /// takes: it records that a formula written now uses the sheet names as
    /// they are after that many renames and deletes.
    #[must_use]
    pub fn change_count(&self) -> usize {
        self.state.changes.len()
    }

    /// The renames and deletes the calls so far made, for the formulas added
    /// to worksheets
    /// ([`SheetEdit::follow_sheet_changes`](crate::sheet::SheetEdit::follow_sheet_changes),
    /// [`DataValidations::follow_sheet_changes`](crate::sheet::DataValidations::follow_sheet_changes)).
    /// Call it after the last rename and delete, and before
    /// [`apply`](Self::apply), which takes the edit. Call it once and clone
    /// the result for each sheet: each call builds an index of the changes.
    #[must_use]
    pub fn sheet_changes(&self) -> SheetChanges {
        let changes = Rc::clone(&self.state.changes);
        SheetChanges::new(changes, Rc::clone(&self.state.sheet_ids))
    }

    /// Adds a sheet named `name` at position `at` (after the last sheet when
    /// `None`), visible, a worksheet with `content` (an empty one when
    /// `None`).
    ///
    /// # Errors
    ///
    /// A name [`check_sheet_name`](super::check_sheet_name) refuses against the
    /// sheets' names, [`StructureError::PositionOutOfRange`] when `at` is past
    /// the number of sheets, [`StructureError::SheetIdExhausted`] when no
    /// `sheetId` is left.
    pub fn add_sheet(
        &mut self,
        name: &str,
        at: Option<usize>,
        content: Option<Box<dyn PartWriter + 'r>>,
    ) -> Result<(), StructureError> {
        self.state.add_sheet(name, at, content)
    }

    /// Renames the sheet `old` (letter case aside) to `new`, and writes `new`
    /// in the defined names' formulas that name it.
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`] when no sheet is named `old`, or a
    /// name [`check_sheet_name`](super::check_sheet_name) refuses against the
    /// other sheets' names.
    pub fn rename_sheet(&mut self, old: &str, new: &str) -> Result<(), StructureError> {
        self.state.rename_sheet(old, new)
    }

    /// Deletes the sheet `name` (letter case aside): the defined names scoped
    /// to it are removed, a formula that names it gets `#REF!` or, for a 3-D
    /// reference, the next sheet inward, and a view that points at it points
    /// at the next visible sheet (else the last visible sheet before it).
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`], [`StructureError::LastSheet`] for
    /// the only sheet and [`StructureError::LastVisibleSheet`] when no other
    /// sheet is visible.
    pub fn delete_sheet(&mut self, name: &str) -> Result<(), StructureError> {
        self.state.delete_sheet(name)
    }

    /// Moves the sheet `name` (letter case aside) to position `to`.
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`], or
    /// [`StructureError::PositionOutOfRange`] when `to` is not a position of
    /// a sheet.
    pub fn move_sheet(&mut self, name: &str, to: usize) -> Result<(), StructureError> {
        self.state.move_sheet(name, to)
    }

    /// Sets the defined name `name`, scoped to the sheet `scope` (the
    /// workbook when `None`), to `formula`, a formula with no leading `=`. A
    /// built-in name is written as ECMA-376-1:2016 §18.2.5 spells it
    /// (`_xlnm.Print_Area`). A definition of the same name in the same
    /// scope, letter case aside and the `_xHHHH_` escapes of the file undone,
    /// is replaced where it is, its other attributes kept: the last one when
    /// the scope has several, which is the one Excel keeps. A name is
    /// refused when it equals the name of a table of the opened workbook, a
    /// deleted sheet's included. A name whose `localSheetId` names no sheet of the opened
    /// workbook is not replaced by the same name set for a sheet, even when
    /// the sheet is at that position now: the name is added beside it.
    ///
    /// # Errors
    ///
    /// A name [`check_defined_name`](super::check_defined_name) refuses,
    /// [`StructureError::SheetMissing`] for `scope`,
    /// [`StructureError::FormulaMalformed`],
    /// [`StructureError::FormulaSheetMissing`] and
    /// [`StructureError::DefinedNamesTooMany`].
    pub fn set_defined_name(
        &mut self,
        name: &str,
        scope: Option<&str>,
        formula: &str,
    ) -> Result<(), StructureError> {
        self.state.set_defined_name(name, scope, formula)
    }

    /// Removes the defined name `name` (letter case aside and the `_xHHHH_`
    /// escapes of the file undone) scoped to the sheet `scope` (the workbook
    /// when `None`): every definition of the name when the scope has several.
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`] for `scope`, or
    /// [`StructureError::DefinedNameMissing`].
    pub fn remove_defined_name(
        &mut self,
        name: &str,
        scope: Option<&str>,
    ) -> Result<(), StructureError> {
        self.state.remove_defined_name(name, scope)
    }

    /// Sets the visibility (`state`) of the sheet `name` (letter case
    /// aside). A sheet already in `state` is left as it is. A view that
    /// points at a visible sheet that is hidden or very hidden points at the
    /// next visible sheet (else the last visible sheet before it), as it does
    /// after a delete; a sheet that is hidden and made very hidden, or shown,
    /// moves no view. A workbook with no `workbookView` gets one when its
    /// first sheet is hidden, since a missing `activeTab` names that sheet.
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`], and
    /// [`StructureError::LastVisibleSheet`] when `state` hides the only
    /// visible sheet.
    pub fn set_sheet_state(&mut self, name: &str, state: SheetState) -> Result<(), StructureError> {
        self.state.set_sheet_state(name, state)
    }

    /// Makes the sheet `name` (letter case aside) the active sheet of every
    /// workbook view, and the first sheet shown in a view whose first sheet
    /// is after it. A workbook with no `workbookView` gets one, written when
    /// the sheet is not the first.
    ///
    /// # Errors
    ///
    /// [`StructureError::SheetMissing`], and [`StructureError::SheetHidden`]
    /// for a sheet that is hidden or very hidden.
    pub fn set_active_sheet(&mut self, name: &str) -> Result<(), StructureError> {
        self.state.set_active_sheet(name)
    }
}
