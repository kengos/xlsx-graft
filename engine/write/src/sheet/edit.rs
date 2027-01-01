//! [`SheetEdit`]: changes to a worksheet that is already in a package: merge
//! and unmerge cells, set column widths and row heights, freeze panes,
//! set or remove its filter, protect the sheet, add and remove links, add a table, write the value and the format of cells, clear the
//! values a merged range hides, append rows at the end of the sheet, and
//! replace the rows of the sheet.
//!
//! `open` reads the part once (`edit/open.rs`) and the tables of the sheet
//! (`edit/tables.rs`); each call checks its arguments against what was read
//! and the calls before, and changes nothing when it returns an error; `apply`
//! passes to `PackageEdit::replace` one rewriter (`edit/apply.rs`) that
//! streams the part and writes what the calls changed, each kind of element by its
//! concern (`merges`, `columns`, `rows`, `cells`, `panes`, `auto_filter`, `protection`,
//! `hyperlinks`, `legacy_drawing`, `table_parts`, and
//! `dimension`, widened to hold the cells written), and every other byte as
//! it was. An `mc:AlternateContent` is looked ahead to know
//! the kind it wraps, and the kinds that one hides are kept
//! (`edit/wrapped.rs`). Call `StructureEdit::apply` before
//! `SheetEdit::apply` ([`SheetEdit::apply`] says why).
//!
//! The calls are in the files of their concerns: `merge` and `unmerge` in
//! `edit/merges.rs`, `set_column_width` in `edit/columns.rs`, `set_row_height`
//! in `edit/rows.rs`, `freeze_panes` in `edit/panes.rs`, `set_auto_filter` and
//! `remove_auto_filter` in `edit/auto_filter.rs`, `protect` and
//! `unprotect` in `edit/protection.rs`, `add_hyperlink` and
//! `remove_hyperlinks` in `edit/hyperlinks.rs`, `notes` (which reads the notes of
//! the sheet) in `edit/notes.rs`, `set_legacy_drawing` in
//! `edit/legacy_drawing.rs`, `add_table_part` in
//! `edit/table_parts.rs`, `set_cell` and `set_cell_style` in
//! `edit/cells.rs`, `clear_merged_values` in `edit/cells/clear.rs`,
//! `append_rows` and `last_row` in `edit/append.rs`, `replace_rows` in
//! `edit/replace.rs`, and `part_cell_formats`, which reads the `s` of cells of
//! the part again, in `edit/formats.rs`.
//!
//! `set_column_width`, `set_row_height` and `freeze_panes` check their
//! arguments with `ColumnWidth::new`, `RowHeight::new` and `FrozenPanes::new`,
//! and `merge` checks its range as `MergedCells::new` does; each refuses with
//! a [`SheetError`] what Excel cannot hold. `protect` takes a
//! [`SheetProtection`], which was checked when it was made.

mod append;
mod apply;
mod auto_filter;
mod cells;
mod columns;
mod dimension;
mod formats;
mod hyperlinks;
mod id_prefix;
mod legacy_drawing;
mod merges;
pub(in crate::sheet) mod name;
mod notes;
mod open;
mod panes;
mod pass;
mod protection;
mod refuse;
mod relationship_numbers;
mod replace;
mod rows;
mod table_parts;
mod tables;
pub(in crate::sheet) mod tag;
mod wrapped;

use crate::SpooledRows;
use crate::error::WriteError;
use crate::limits::WriteLimits;
use crate::sheet::WorksheetChild;
use crate::table::ExistingTable;
use append::Appended;
use auto_filter::FilterEdit;
use cells::CellOps;
use columns::ColumnOps;
use hyperlinks::HyperlinksEdit;
use legacy_drawing::LegacyDrawingEdit;
pub use merges::MergeAllError;
use merges::Merges;
pub(crate) use name::{Resolved, is_main};
use panes::PaneEdit;
pub(crate) use pass::through;
use protection::ProtectionEdit;
use rows::RowOps;
use std::io::{Read, Seek};
use table_parts::TablePartsEdit;
pub use tables::TableHeader;
pub(crate) use tag::{attribute, is_true, retag};
pub use wrapped::Veiled;
pub(crate) use wrapped::{Reach, WrappedChildren};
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
/// does not repeat (`sheetViews`, `sheetData`, `mergeCells`, `sheetProtection`,
/// `hyperlinks`, `tableParts`, `autoFilter` with the `sortState` beside it,
/// and `dimension` when a cell is written: it is read to be widened) cannot be
/// edited: `apply` passes `PackageEdit::replace` a rewriter that
/// refuses it, so `finish` reports an `xml_schema_invalid` at the part and
/// writes nothing ([`apply`](Self::apply) says more). A part a table is added to
/// is refused too when an `mc:AlternateContent` is around its `autoFilter`, or
/// around or inside its `tableParts`, `mergeCells` or `sheetData`, and one whose
/// filter is set or removed when it is around the `autoFilter` or the
/// `sortState`, and one whose links change when it is around the `hyperlinks` or
/// a child of it ([`veiled`](Self::veiled)).
///
/// The cells the calls write (`set_cell`, `set_cell_style`), the cells a
/// `clear_merged_values` clears and the rows `append_rows` appends are applied
/// in the one stream of `sheetData`: the part's cells are not held, and a cell
/// that has no call is written as it was. Writing the value of a cell does
/// not correct what depends on it: the cached values of formulas and the
/// `calcChain` stay as they were, so the caller that writes the cells of an
/// existing sheet asks, in the same edit, for the recalculation the workbook
/// part's `calcPr` says (a recalculation request: `fullCalcOnLoad` and the removal of `calcChain`); and `sharedStrings` is neither read nor
/// written, so a `t="s"` cell that is overwritten leaves its `<si>` in the
/// table and the `count` of the `sst` as it was. The memory of the edit is in
/// proportion to the number of the cells written, the lengths of their
/// strings, the number of ranges cleared (a range is held as its corners), the
/// number of links of the sheet (one is held as its corners and the number of
/// its relationship) and
/// the number of tables of the sheet (the names of their columns are not held);
/// the appended rows and the rows that replace the part's rows are held
/// deflated, in memory or in a spool, as the `RowsWriter` that made them held
/// them.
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
    filter: FilterEdit,
    protection: ProtectionEdit,
    hyperlinks: HyperlinksEdit,
    legacy_drawing: LegacyDrawingEdit,
    table_parts: TablePartsEdit,
    /// The kinds of child that an `mc:AlternateContent` of the part veils.
    wrapped: WrappedChildren<WorksheetChild>,
    appended: Option<Appended>,
    /// The rows that replace the rows of the part's `sheetData`
    /// (`replace_rows`).
    replaced: Option<SpooledRows>,
    /// The tables of the sheet.
    tables: Vec<ExistingTable>,
    /// Whether every table part of the sheet gave a range, and so is in `tables`.
    all_tables_ranged: bool,
    /// Those that have a header row.
    headers: Vec<TableHeader>,
    /// The greatest `r` of the part's rows, 0 for none.
    part_last_row: u32,
}

impl SheetEdit {
    /// Reads the worksheet `part` of `package` once, as a stream under
    /// `limits.xml`: the ranges it merges, whether it has frozen panes, a filter
    /// or a protection, and the [`tables`](Self::tables) whose parts its
    /// Relationships part targets. Nothing is held of the cells, columns or rows,
    /// nor of the names of the columns of a table.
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

    /// The tables of the sheet, in the order of the sheet's relationships, as
    /// their parts said when the sheet was opened; one whose `ref` is left out or
    /// is not a range is not in the list. The rows a call appends or replaces
    /// change no table: the caller gives a table that follows them its new range
    /// with a [`TableEdit`](crate::table::TableEdit), when
    /// [`table_neighbors_known`](Self::table_neighbors_known).
    #[must_use]
    pub fn tables(&self) -> &[ExistingTable] {
        &self.tables
    }

    /// The tables of the sheet that have a header row, in the order of the
    /// sheet's relationships, read when the sheet was opened. A table with
    /// `headerRowCount="0"`, and one whose `ref` is left out or is not a
    /// range, is not in the list.
    ///
    /// The caller that writes a value to a cell of a header, or replaces the
    /// rows of a sheet that has a table with a header row by rows that do not
    /// hold the names of its columns there, refuses it: Excel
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
