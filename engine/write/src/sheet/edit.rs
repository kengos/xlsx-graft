//! [`SheetEdit`]: changes to a worksheet that is already in a package: merge
//! and unmerge cells, set column widths and row heights, freeze panes, protect
//! the sheet, add and remove data validations, write the value and the format
//! of cells, clear the values a merged range hides, append rows at the end of
//! the sheet, and replace the rows of the sheet.
//!
//! `open` reads the part once (`edit/open.rs`) and the tables of the sheet
//! (`edit/tables.rs`); each call checks its arguments against what was read
//! and the calls before, and changes nothing when it returns an error; `apply`
//! passes to `PackageEdit::replace` one rewriter (`edit/apply.rs`) that
//! streams the part and writes what the calls changed, each kind of element by
//! its concern (`merges`, `columns`, `rows`, `cells`, `panes`, `protection`,
//! `validations`, and `dimension`, widened to hold the cells written), and
//! every other byte as it was. An `mc:AlternateContent` is looked ahead to
//! know the kind it wraps (`edit/wrapped.rs`). Call `StructureEdit::apply`
//! before `SheetEdit::apply` ([`SheetEdit::apply`] says why).
//!
//! The calls are in the files of their concerns: `merge` and `unmerge` in
//! `edit/merges.rs`, `set_column_width` in `edit/columns.rs`, `set_row_height`
//! in `edit/rows.rs`, `freeze_panes` in `edit/panes.rs`, `protect` and
//! `unprotect` in `edit/protection.rs`, `add_data_validation` and
//! `remove_data_validations` in `edit/validations.rs` (with the list of each
//! form in `edit/rule_list.rs` and the `extLst` in `edit/ext_lst.rs`),
//! `set_cell` and `set_cell_style` in `edit/cells.rs`, `clear_merged_values`
//! in `edit/cells/clear.rs`, `append_rows` and `last_row` in `edit/append.rs`,
//! `replace_rows` in `edit/replace.rs`, and `part_cell_formats`, which reads
//! the `s` of cells of the part again, in `edit/formats.rs`.
//!
//! `set_column_width`, `set_row_height` and `freeze_panes` check their
//! arguments with `ColumnWidth::new`, `RowHeight::new` and `FrozenPanes::new`,
//! and `merge` checks its range as `MergedCells::new` does; each refuses with
//! a [`SheetError`] what Excel cannot hold. `protect` takes a
//! [`SheetProtection`], which was checked when it was made.

mod append;
mod apply;
mod cells;
mod columns;
mod dimension;
mod ext_lst;
mod formats;
mod merges;
pub(in crate::sheet) mod name;
mod open;
mod panes;
mod pass;
mod protection;
mod refuse;
mod replace;
mod rows;
mod rule_list;
mod sqref_reader;
mod tables;
pub(in crate::sheet) mod tag;
mod validations;
mod wrapped;

use crate::SpooledRows;
use crate::error::WriteError;
use crate::limits::WriteLimits;
use append::Appended;
use cells::CellOps;
use columns::ColumnOps;
pub use merges::MergeAllError;
use merges::Merges;
use panes::PaneEdit;
use protection::ProtectionEdit;
use rows::RowOps;
use std::io::{Read, Seek};
pub use tables::TableHeader;
use validations::Validations;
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
/// does not repeat (`sheetViews`, `sheetData`, `mergeCells`,
/// `sheetProtection`, `dataValidations`, `extLst`, and `dimension` when a cell
/// is written: it is read to be widened) cannot be edited: `apply` passes
/// `PackageEdit::replace` a rewriter that refuses it, so `finish` reports an
/// `xml_schema_invalid` at the part and writes nothing ([`apply`](Self::apply)
/// says more). A list of data validations that is written again and holds an
/// `mc:AlternateContent` as a child is refused in the same way.
///
/// The cells the calls write (`set_cell`, `set_cell_style`), the cells a
/// `clear_merged_values` clears and the rows `append_rows` appends are applied
/// in the one stream of `sheetData`: the part's cells are not held, and a cell
/// that has no call is written as it was. Writing the value of a cell does not
/// correct what depends on it: the cached values of formulas and the
/// `calcChain` stay as they were, so the caller that writes the cells of an
/// existing sheet asks, in the same edit, for the recalculation the workbook
/// part's `calcPr` says (a recalculation request: `fullCalcOnLoad` and the
/// removal of `calcChain`); and `sharedStrings` is neither read nor written,
/// so a `t="s"` cell that is overwritten leaves its `<si>` in the table and
/// the `count` of the `sst` as it was. The memory of the edit is in proportion
/// to the number of the cells written, the lengths of their strings and the
/// number of ranges cleared (a range is held as its corners); the appended
/// rows and the rows that replace the part's rows are held deflated, in memory
/// or in a spool, as the `RowsWriter` that made them held them. The ranges of
/// the data validations, the part's and those added, are held (at most 262,144
/// in each list), and the rules added are also held as XML, in memory or in a
/// spool.
///
/// [`replace_rows`](Self::replace_rows) replaces the rows of the part by
/// the rows a `RowsWriter` wrote, as `append_rows` takes them: it is the one
/// call for the rows of a sheet, not one more to combine with the calls that
/// change a row (a call that changes a row is refused after `replace_rows`,
/// and `replace_rows` is refused after such a call), and the part's rows are
/// read and not written, and are not checked.
#[derive(Debug)]
pub struct SheetEdit {
    part: PartName,
    limits: WriteLimits,
    merges: Merges,
    columns: ColumnOps,
    rows: RowOps,
    cells: CellOps,
    panes: PaneEdit,
    protection: ProtectionEdit,
    validations: Validations,
    appended: Option<Appended>,
    /// The rows that replace the rows of the part's `sheetData`
    /// (`replace_rows`).
    replaced: Option<SpooledRows>,
    /// The tables of the sheet that have a header row.
    headers: Vec<TableHeader>,
    /// The greatest `r` of the part's rows, 0 for none.
    part_last_row: u32,
}

impl SheetEdit {
    /// Reads the worksheet `part` of `package` once, as a stream under
    /// `limits.xml`: the ranges it merges, the ranges of its data validations
    /// (of SpreadsheetML itself and of the x14 extension), whether it has
    /// frozen panes or a protection, and the `ref` of each table its
    /// Relationships part targets. Nothing is held of the cells, columns or
    /// rows.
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

    /// The tables of the sheet that have a header row, in the order of the
    /// sheet's relationships, read when the sheet was opened. A table with
    /// `headerRowCount="0"`, and one whose `ref` is left out or is not a
    /// range, is not in the list.
    ///
    /// The caller that writes a value to a cell of a header, or replaces the
    /// rows of a sheet that has a table with a header row, refuses it: Excel
    /// repairs a workbook in which the header cell of a table holds a value
    /// other than its column's name, and `set_cell`, `clear_merged_values` and
    /// `replace_rows` do not refuse such a write.
    #[must_use]
    pub fn table_headers(&self) -> &[TableHeader] {
        &self.headers
    }
}

#[cfg(test)]
mod tests;
