//! `SheetEdit::apply` and the rewriter it gives `PackageEdit::replace`
//! (`apply/rewriter.rs`): the worksheet is read once, and written with each
//! root child that a call changed written by its concern (`merges`,
//! `columns`, `rows`, `cells`, `panes`, `auto_filter`, `protection`, `hyperlinks`, `legacy_drawing`, `table_parts`, `dimension`), the kinds the part lacks
//! written where `ChildPlacer` says, and every other byte as it was.

mod rewriter;

use super::SheetEdit;
use super::refuse::refuse;
use super::wrapped::{BESIDE_TABLE, FILTER};
use crate::error::WriteError;
use crate::sheet::WorksheetChild;
use crate::{PackageEdit, SpooledRows};
use rewriter::SheetRewriter;
use std::io::{BufRead, Read, Seek, Write};
use xlsx_graft_xml::XmlRewriter;

/// The rewriter every concern writes through: the part's input and output
/// as trait objects.
pub(super) type Rw<'a> = XmlRewriter<&'a mut dyn BufRead, &'a mut dyn Write>;

impl SheetEdit {
    /// Whether the calls change the part.
    fn changed(&self) -> bool {
        self.merges.changed()
            || !self.columns.is_empty()
            || !self.rows.is_empty()
            || !self.cells.is_empty()
            || self.has_appended()
            || self.replaced.is_some()
            || self.panes.changed()
            || self.filter.changed()
            || self.protection.changed()
            || self.hyperlinks.changed()
            || self.legacy_drawing.changed()
            || self.table_parts.changed()
    }

    /// Whether `apply` adds a `sheetViews` because a height is set and the
    /// part has no `sheetViews`: a `set_row_height` call set a height, or a
    /// row of the rows `append_rows` took or `replace_rows` took has a height
    /// (`Row::height`).
    pub(super) fn adds_views(&self) -> bool {
        let appended = (self.appended.as_ref()).is_some_and(|a| a.rows.has_heights());
        let replaced = (self.replaced.as_ref()).is_some_and(SpooledRows::has_heights);
        let heights = self.rows.has_heights() || appended || replaced;
        self.panes.adds_views(heights)
    }

    /// The kinds of child the calls change.
    fn wanted(&self) -> Vec<WorksheetChild> {
        let kinds = [
            (self.merges.changed(), WorksheetChild::MergeCells),
            (!self.columns.is_empty(), WorksheetChild::Cols),
            // A range cleared adds no cell, so it does not widen `dimension`;
            // the rows replaced set it, also when they have no cell.
            (
                self.bounds().is_some() || self.replaced.is_some(),
                WorksheetChild::Dimension,
            ),
            (
                !self.rows.is_empty()
                    || !self.cells.is_empty()
                    || self.has_appended()
                    || self.replaced.is_some(),
                WorksheetChild::SheetData,
            ),
            (
                self.panes.changed() || self.adds_views(),
                WorksheetChild::SheetViews,
            ),
            (self.filter.changed(), WorksheetChild::AutoFilter),
            (self.filter.changed(), WorksheetChild::SortState),
            (self.protection.changed(), WorksheetChild::SheetProtection),
            (self.hyperlinks.changed(), WorksheetChild::Hyperlinks),
            (self.legacy_drawing.changed(), WorksheetChild::LegacyDrawing),
            (self.table_parts.changed(), WorksheetChild::TableParts),
        ];
        (kinds.into_iter())
            .filter_map(|(wanted, kind)| wanted.then_some(kind))
            .collect()
    }

    /// Refuses the part when a kind the calls depend on is veiled
    /// ([`veiled`](Self::veiled)), at the first one in the order of the part:
    /// the kinds of [`FILTER`] for a filter that changes, those of
    /// [`BESIDE_TABLE`] for a table added, the `hyperlinks` for a link added or
    /// removed, the `legacyDrawing` for one added. The rewriter asks before it writes.
    fn refuse_veiled(&self) -> Result<(), WriteError> {
        let asked = [
            (self.filter.changed(), &FILTER[..]),
            (self.table_parts.changed(), &BESIDE_TABLE[..]),
            (self.hyperlinks.changed(), &[WorksheetChild::Hyperlinks][..]),
            (
                self.legacy_drawing.changed(),
                &[WorksheetChild::LegacyDrawing][..],
            ),
        ];
        let kinds: Vec<WorksheetChild> = (asked.into_iter().filter(|(asks, _)| *asks))
            .flat_map(|(_, kinds)| kinds.iter().copied())
            .collect();
        let veiled = self.veiled(&kinds);
        veiled.map_or(Ok(()), |found| Err(refuse(found.offset, found.kind)))
    }

    /// Hands `edit` a rewriter that makes the changes the calls recorded, or
    /// nothing when no call changes the part: when no call was made, or the
    /// only calls were `unprotect` on a sheet with no `sheetProtection`,
    /// `remove_auto_filter` on a sheet with no `autoFilter` and
    /// `freeze_panes(0, 0)` on a sheet with no `pane`. A `merge` or an
    /// `unmerge` that returned `Ok` always changes the part, and so does a
    /// `set_column_width` or a `set_row_height` (even to the value the part
    /// has: the `col` and `row` elements of the part are not held, so a
    /// width or a height that is already there is not known). A
    /// `replace_rows` that returned `Ok` always changes the part too, also
    /// with rows that write nothing (an empty `sheetData` is written, or none for
    /// a part that has none).
    ///
    /// The part is read once as it is when the edit is written, and written
    /// with the elements the calls changed, in the order of the schema
    /// (ECMA-376-1:2016 §18.3.1.99), and every other byte as it was: the
    /// elements the engine does not know, an `mc:AlternateContent` and the
    /// cells included. Elements written new take the prefix of the root.
    /// A new `col` is written before the first `col` of the part whose `min` is
    /// past the width's columns, or before the end of the last `cols`; a part
    /// whose `col`s are not in ascending order of `min` gets no `col` for a
    /// width in columns below the greatest `max` read that no `col` covers
    /// (`columns/stream.rs`). A `row` whose number was
    /// already seen (rows out of order, or twice) and a `col` whose `min` or
    /// `max` is not a column are written as they are.
    ///
    /// # The cells
    ///
    /// The cells that `set_cell` and `set_cell_style` wrote are written in
    /// the `sheetData` (`edit/cells.rs`): a `c` the table has a value for is
    /// replaced (only its `s` is kept, unless the call gave one) and one it
    /// has a format for gets the new `s`; the cells and the rows the part
    /// lacks are written in the order of their numbers. The `spans` of a
    /// row that has a cell written is removed. The `ref` of the `dimension`
    /// is widened to hold the cells written, when it reads as a range and is
    /// narrower. A formula's cached values and the `calcChain` are not
    /// corrected: the caller asks for a recalculation (`fullCalcOnLoad` and the removal of `calcChain`), and
    /// `sharedStrings` is neither read nor written.
    ///
    /// # The cleared values and the appended rows
    ///
    /// A cell of a range that `clear_merged_values` cleared (not its top-left
    /// cell) that the part has is written as `<c r s/>`: its `s` is kept, and
    /// its value, formula and other attributes are not. No cell or row is added
    /// for a clear, and the `spans` of its rows and the `dimension` are left
    /// as they are. The rows that `append_rows` took are written at the end
    /// of `sheetData` (in a new `sheetData` for a part with an empty one or
    /// none), after the rows written for the heights and the cells, and the
    /// `dimension` is widened to hold their cells.
    ///
    /// # The replaced rows
    ///
    /// The rows that `replace_rows` took are written in the `sheetData` the
    /// part has, in place of its content: the `row` and `c` elements of the
    /// part are read and not written, and are not checked (so the
    /// checks of `r` under "Errors" do not apply). The `ref` of the
    /// `dimension` is set to the range of the cells of the rows (`A1` for
    /// none), and a part with no `dimension` gets none. A `calcChain` and the
    /// formulas that read the cells are not corrected, as for the cells
    /// written ([`SheetEdit::replace_rows`] says what the caller handles in
    /// the same edit: the recalculation, the table headers, `sharedStrings`
    /// and `PivotRefresh`).
    ///
    /// # The links
    ///
    /// The `hyperlink`s that `remove_hyperlinks` removed are left out, and those
    /// that `add_hyperlink` added are written after the others; a `hyperlinks`
    /// left with none is not written. Each relationship of the sheet to what is
    /// outside the package, of the type of a link, that only links removed name
    /// is left out of the package ([`PackageEdit::unlink`]).
    ///
    /// # A part that is refused
    ///
    /// The part is refused when an element of a kind the calls changed
    /// (`mergeCells`, `cols`, `sheetData`, `sheetViews`, `sheetProtection`,
    /// `hyperlinks`, `tableParts`, `autoFilter` with the `sortState` beside it or
    /// `dimension`, only the ones this edit changes: `dimension` when a cell
    /// is written, the appended rows have a cell or the rows are replaced) is
    /// out of the schema's order (it comes after the place its kind was written), is wrapped in
    /// `mc:AlternateContent` (only the first element of the first `mc:Choice`
    /// is looked at), or is a second element of a kind that does not
    /// repeat (`sheetViews`, `sheetData`, `mergeCells`, `sheetProtection`,
    /// `hyperlinks`, `tableParts`, `autoFilter`, `sortState`, `dimension`; see
    /// `WorksheetChild::repeats`): the rewriter returns [`WriteError::Invalid`]
    /// (`xml_schema_invalid`, `unexpected_element`, naming the kind, at the
    /// offset of the element or of the wrapper in the part it reads), so
    /// [`PackageEdit::finish`] pushes the diagnostic at the part, writes no
    /// zip and returns `Ok(None)`. An element of a kind no call changed passes
    /// through wherever it is.
    ///
    /// Before anything is written, the part is refused in the same way when an
    /// `mc:AlternateContent` hides an element of a kind the calls depend on, in
    /// any place ([`veiled`](Self::veiled)): one around the `autoFilter` or the
    /// `sortState` when the filter is set, or removed from a sheet that has one;
    /// one around the `autoFilter`, or around or inside the `tableParts`, the
    /// `mergeCells` or the `sheetData`, when a table is added; one around the
    /// `hyperlinks`, or a child of it, when a link is added or removed. The offset is
    /// that of the outermost `mc:AlternateContent` in the part that was
    /// opened. The calls that write the other kinds do not ask this.
    ///
    /// # Call `StructureEdit::apply` first
    ///
    /// When the same `PackageEdit` also takes a
    /// [`StructureEdit`](crate::structure::StructureEdit), call its `apply`
    /// before `SheetEdit::apply`, as `PackageEdit::replace` says: the rewriters of a
    /// part run in the order of the `replace` calls, each reading the output
    /// of the one before. `StructureEdit::apply` decides from the original
    /// part whether to rewrite it, so with its rewriter first, the decision
    /// and the rewriter's input are the same bytes. The rewriter of
    /// `SheetEdit::apply` writes through the `tabSelected` and the formulas
    /// that `StructureEdit` wrote.
    /// In the reverse order the rewriter of `StructureEdit` would read what
    /// the rewriter of `SheetEdit::apply` wrote, and a formula that the
    /// rewriter of `SheetEdit::apply` (or a later edit that rewrites formulas)
    /// writes with a sheet name would be read as written before the renames,
    /// and rewritten again. The caller that makes both calls keeps
    /// that order.
    ///
    /// # Errors
    ///
    /// [`WriteError::PartMissing`] when the calls changed the part and it is
    /// not in `edit`: it was removed (`StructureEdit` deleted its sheet).
    /// [`WriteError::RelationshipsUnknown`] when a relationship that only links
    /// removed name is to be left out and those of the sheet are not all known.
    /// While `edit` is written, [`WriteError::Invalid`] (an
    /// `xml_schema_invalid` with `invalid_value` for `r`) in two cases.
    /// The `r` of a `row` is checked in every `row` of the `sheetData` when
    /// any `set_row_height`, `set_cell`, `set_cell_style` or
    /// `clear_merged_values` call was made, or rows to write were appended:
    /// an `r` that is not 1 to 1,048,576, or none after row 1,048,576. The
    /// `r` of a `c` is checked when any cell was written (`set_cell` or
    /// `set_cell_style`) or cleared (`clear_merged_values`): in every `c` of
    /// each row up to the last row that has a cell written or is the last
    /// row of a range cleared, the `c` of the rows written (to place the cells)
    /// and the `c` of the other rows (for the formula check below) alike,
    /// but not in the rows after it. A `c` whose `r` cannot be read as a
    /// cell, whose row is not the row it is in, or that has no `r` after
    /// column XFD, is refused. A `row` whose number was already read is
    /// written as it is, and its `c` are not checked.
    ///
    /// [`WriteError::CellInFormula`] (a call's mistake, not a diagnostic)
    /// when a cell written with a value, or cleared, is owned by a formula of
    /// the part: see [`SheetEdit::set_cell`] and
    /// [`SheetEdit::clear_merged_values`].
    pub fn apply<'r, R: Read + Seek>(
        self,
        edit: &mut PackageEdit<'r, R>,
    ) -> Result<(), WriteError> {
        if !self.changed() {
            return Ok(());
        }
        let part = self.part.clone();
        self.hyperlinks.unlink(edit, &part)?;
        edit.replace(&part, Box::new(SheetRewriter::new(self)))
    }
}
