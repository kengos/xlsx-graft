//! [`SheetEdit`]: changes to a worksheet that is already in a package: merge
//! and unmerge cells, set column widths and row heights, freeze panes and
//! protect the sheet.
//!
//! `open` reads the part once (`edit/open.rs`) and the tables of the sheet
//! (`edit/tables.rs`); each call checks its arguments against what was read
//! and the calls before, and changes nothing when it returns an error; `apply`
//! passes to `PackageEdit::replace` one rewriter (`edit/apply.rs`) that
//! streams the part and writes what the calls changed, each kind of element by its
//! concern (`merges`, `columns`, `rows`, `panes`, `protection`), and every
//! other byte as it was. An `mc:AlternateContent` is looked ahead to know
//! the kind it wraps (`edit/wrapped.rs`). Call `StructureEdit::apply` before
//! `SheetEdit::apply` ([`SheetEdit::apply`] says why).
//!
//! The calls are in the files of their concerns: `merge` and `unmerge` in
//! `edit/merges.rs`, `set_column_width` in `edit/columns.rs`, `set_row_height`
//! in `edit/rows.rs`, `freeze_panes` in `edit/panes.rs`, `protect` and
//! `unprotect` in `edit/protection.rs`.
//!
//! `set_column_width`, `set_row_height` and `freeze_panes` check their
//! arguments with `ColumnWidth::new`, `RowHeight::new` and `FrozenPanes::new`,
//! and `merge` checks its range as `MergedCells::new` does; each refuses with
//! a [`SheetError`] what Excel cannot hold. `protect` takes a
//! [`SheetProtection`], which was checked when it was made.

mod apply;
mod columns;
mod merges;
mod name;
mod open;
mod panes;
mod pass;
mod protection;
mod refuse;
mod rows;
mod tables;
mod tag;
mod wrapped;

use crate::error::WriteError;
use crate::limits::WriteLimits;
use columns::ColumnOps;
use merges::Merges;
use panes::PaneEdit;
use protection::ProtectionEdit;
use rows::RowOps;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Package, PartName};

/// Changes to a worksheet of a package: what [`open`](Self::open) read of it
/// and what the calls since changed, written by [`apply`](Self::apply).
///
/// A sheet is edited by its part, and a sheet added in the same edit has no
/// part in the package to open: write the cells, columns and the rest of a new
/// sheet with the `PartWriter` that writes the new sheet.
///
/// A part whose edited element (a kind a call changes) is out of the schema's
/// order, wrapped in `mc:AlternateContent`, or a second element of a kind that
/// does not repeat (`sheetViews`, `sheetData`, `mergeCells`, `sheetProtection`)
/// cannot be edited: `apply` passes `PackageEdit::replace` a rewriter that
/// refuses it, so `finish` reports an `xml_schema_invalid` at the part and
/// writes nothing ([`apply`](Self::apply) says more).
#[derive(Debug)]
pub struct SheetEdit {
    part: PartName,
    limits: WriteLimits,
    merges: Merges,
    columns: ColumnOps,
    rows: RowOps,
    panes: PaneEdit,
    protection: ProtectionEdit,
}

impl SheetEdit {
    /// Reads the worksheet `part` of `package` once, as a stream under
    /// `limits.xml`: the ranges it merges, whether it has frozen panes or a
    /// protection, and the `ref` of each table its Relationships part
    /// targets. Nothing is held of the cells, columns or rows.
    ///
    /// A problem in the part is a diagnostic and `Ok(None)`: the part cannot
    /// be read (damaged, or past the XML limits), its XML is not well formed,
    /// its root is not a `worksheet` of the main namespace (Transitional or
    /// Strict: `xml_schema_invalid`, `unexpected_element`), or a table part
    /// of the sheet cannot be read.
    ///
    /// # Errors
    ///
    /// [`WriteError::PartMissing`] when `package` has no part `part` (a sheet
    /// added in the same edit has none), [`WriteError::PartReserved`] for a
    /// Relationships part, [`WriteError::Io`] when reading the package fails.
    pub fn open<R: Read + Seek>(
        package: &mut Package<R>,
        part: &PartName,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<Option<Self>, WriteError> {
        Self::read(package, part, limits, diagnostics)
    }
}

#[cfg(test)]
mod tests;
