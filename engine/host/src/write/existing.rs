//! [`ExistingSheet`]: a worksheet the workbook had, which the `cell`,
//! `appendRows`, `replaceRows`, `merge`, `unmerge`, `columnWidth`,
//! `rowHeight`, `freezePanes`, `autoFilter`, `addTable`, `hyperlink`, `note`,
//! `protectSheet` and `unprotectSheet` ops change.
//!
//! The sheet is opened as a [`SheetEdit`] when the first of these ops names it,
//! and each op other than `appendRows`, `replaceRows` and a `merge` without
//! `clearValues` is applied to the `SheetEdit` when the op is read: `unmerge`
//! removes the merged range `range`, a range the part merges (or one an earlier
//! `merge` op gave), `columnWidth` and `rowHeight` set or remove a width or a
//! height (the `height` of a `row` is in points, 0 to 409, or `null` for none),
//! `freezePanes` and `protectSheet` replace the panes and the protection,
//! `autoFilter` replaces or removes the filter (`auto_filter.rs`), and
//! `unprotectSheet` removes the protection. The `merge` ops without
//! `clearValues` are held, each with the line of its op, and given to the edit
//! together when the session saves, so that the ranges are checked in
//! `O((n + k) log 16,384)` and not one at a time: a range that overlaps a
//! range the sheet holds is then `merge_overlap` (hint: that range), and one
//! that overlaps a table of the sheet `merge_table` (hint: the table's `ref`),
//! at the line of its op. A `cell` op writes a cell's value and format as
//! `cells.rs` says, and the cell formats it lays over the part's are held in
//! `formats.rs` until the session saves. A `merge` op with `clearValues` merges
//! its range and clears the values of the range's cells other than its top-left
//! one when the op is applied (`merges.rs`). The `appendRows` and `replaceRows`
//! ops write rows (`rows.rs`); a `rows` op is refused (see [`accepted`]). An
//! `addTable` op writes the header cells of its table, and the table is held
//! until the session saves (`tables.rs`). A `hyperlink` op removes the links of
//! its range from the edit, and its link is held until the session saves
//! (`hyperlink.rs`). The first `note` op reads the notes the sheet has, and a note
//! is held until the session saves (`note.rs`).
//!
//! The session counts what its sheets hold in [`Totals`], so that the limits
//! are on the session: the ranges of the `merge` ops (those without
//! `clearValues` not yet merged, and those with `clearValues`, merged when
//! the op is applied), the runs of columns an op gave a width (a `null` width
//! is a run too), the rows an op gave a height (a `null` height too), the
//! tables added and their columns, the links and the notes added and the bytes they take, and
//! the sheets the session writes rows to.

mod accepted;
mod auto_filter;
mod cells;
mod finish;
mod follow;
mod formats;
mod headers;
mod hyperlink;
mod layout;
mod merges;
mod note;
mod rows;
mod tables;

use self::formats::PendingFormats;
use self::hyperlink::SheetLinks;
use self::merges::HeldMerges;
use self::note::NotedSheet;
use self::rows::SheetRows;
use super::column_runs::ColumnRuns;
use super::held_size::of_relationships;
use super::op_run::Run;
use super::row_stream::Maker;
use super::stop::Stop;
use super::tables::HeldTables;
use super::totals::{Held, Totals};
use crate::rows::Lookups;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use std::rc::Rc;
use xlsx_graft_cell::{CellRef, DateSystem};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Package, PartName};
use xlsx_graft_style::Style;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::{CellRange, SheetEdit, SheetError};
use xlsx_graft_write::table::SharedTables;

pub(super) use accepted::{ExistingOp, accepted};
pub(super) use cells::{Writer, overlay_of};
pub(super) use finish::Finished;

/// A worksheet of the workbook that the session changes.
pub(super) struct ExistingSheet<'s> {
    edit: SheetEdit,
    /// The worksheet part the edit is of.
    part: PartName,
    /// The date system the workbook counts the dates of its cells in.
    system: DateSystem,
    /// The cell formats the `cell` ops laid over the formats of the part, to
    /// resolve when the session saves.
    formats: PendingFormats,
    /// The last op that wrote a value to each cell, for the refusal of a value
    /// for a cell a formula owns.
    writers: BTreeMap<CellRef, Writer>,
    /// The ranges to merge when the session saves.
    merges: HeldMerges,
    /// The line of the last `autoFilter` op, when it gave a range: the filter
    /// is compared with the tables of the sheet when the session saves.
    filter_line: Option<u64>,
    /// The tables `addTable` ops added.
    tables: HeldTables,
    /// The links `hyperlink` ops added.
    links: SheetLinks,
    /// The notes `note` ops added.
    notes: NotedSheet,
    /// The table parts of the workbook that another worksheet targets too,
    /// which the rows of the sheet do not change.
    shared: Rc<SharedTables>,
    /// The columns an op gave a width, or no width, as runs: held to count
    /// them.
    widths: ColumnRuns<Option<f64>>,
    /// The rows an op gave a height, or no height: held to count them.
    heights: BTreeSet<u32>,
    /// What makes the writer of the rows of `appendRows` and `replaceRows`.
    maker: Maker<'s>,
    /// The rows `appendRows` and `replaceRows` ops wrote.
    rows: SheetRows<'s>,
    /// `true` when a `cell`, `rowHeight`, `appendRows`, `addTable` or `merge`
    /// op with `clearValues` changed the rows; `replaceRows` is then refused.
    edited: bool,
    /// The ranges the `merge` ops with `clearValues` cleared, each with the
    /// line of its op.
    clears: Vec<(CellRange, u64)>,
}

/// The `Stop` for an error of the engine that the ops were checked for.
fn engine<T>(result: Result<T, SheetError>) -> Result<T, Stop> {
    result.map_err(|error| Stop::io(error.to_string()))
}

impl<'s> ExistingSheet<'s> {
    /// The sheet whose part `part` `edit` has read, in a workbook that counts
    /// dates in `system` and whose shared table parts are `shared`; `maker`
    /// makes the writer of its rows.
    pub(super) fn new(
        edit: SheetEdit,
        part: PartName,
        (system, maker, shared): (DateSystem, Maker<'s>, Rc<SharedTables>),
    ) -> Self {
        Self {
            edit,
            part,
            system,
            formats: PendingFormats::default(),
            writers: BTreeMap::new(),
            merges: HeldMerges::default(),
            filter_line: None,
            tables: HeldTables::default(),
            links: SheetLinks::default(),
            notes: NotedSheet::default(),
            shared,
            widths: ColumnRuns::default(),
            heights: BTreeSet::new(),
            maker,
            rows: SheetRows::new(),
            edited: false,
            clears: Vec::new(),
        }
    }

    /// The [`ExistingSheet`] of the worksheet at the part `index` of
    /// `package`; `made` is the date system of the workbook, what makes the
    /// writer of its rows, and the table parts more than one worksheet targets.
    ///
    /// # Errors
    ///
    /// `Stop::Failed` when `package` has no part `index` or reading the part
    /// fails; `Stop::Closed` when `SheetEdit::open` pushed a diagnostic for
    /// the part (damaged, not well formed, its root not a `worksheet`, or a
    /// table part that cannot be read).
    pub(super) fn open<R: Read + Seek>(
        package: &mut Package<R>,
        index: usize,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
        made: (DateSystem, Maker<'s>, Rc<SharedTables>),
    ) -> Result<Self, Stop> {
        let part = package.parts().get(index).map(|part| part.name().clone());
        let missing = Stop::io(format!("the part {index} of the package is missing"));
        let part = part.ok_or(missing)?;
        let opened = SheetEdit::open(package, &part, limits, diagnostics);
        let opened = opened.map_err(Stop::from)?.ok_or(Stop::Closed)?;
        let mut sheet = Self::new(opened, part, made);
        sheet.links.relationships = of_relationships(package, index);
        Ok(sheet)
    }

    /// Applies the op `op` of `run`. `reading` is what a `cell` op is read with
    /// (see [`cells`]): the lookups of the style names, and the style the op
    /// lays over its cell's format.
    ///
    /// # Errors
    ///
    /// The `Stop` of the op that a limit or the sheet refuses, and what
    /// `cells.rs` says for a `cell` op.
    pub(super) fn apply(
        &mut self,
        run: &mut Run<'_>,
        op: ExistingOp,
        reading: (&Lookups<'_>, Option<&Style>),
        totals: &mut Totals,
    ) -> Result<(), Stop> {
        match op {
            ExistingOp::Cell(cell) => self.cell(run, cell, reading),
            ExistingOp::AppendRows(line) => self.append_rows(run, &line, reading.0, totals),
            ExistingOp::ReplaceRows(line) => self.replace_rows(run, &line, reading.0, totals),
            ExistingOp::Merge(range) => self.merge(run, range, totals),
            ExistingOp::ClearMerge(range) => self.clear_merge(run, range, totals),
            ExistingOp::Unmerge(range) => self.unmerge(run, range, totals),
            ExistingOp::ColumnWidth { first, last, width } => {
                self.column_width(run, (first, last, width), totals)
            }
            ExistingOp::RowHeight { row, height } => self.row_height(run, row, height, totals),
            ExistingOp::Freeze(panes) => self.freeze(panes),
            ExistingOp::AutoFilter(range) => {
                self.auto_filter(run, range);
                Ok(())
            }
            ExistingOp::AddTable(table) => self.add_table(run, table, totals),
            ExistingOp::Hyperlink(link) => self.hyperlink(run, link, totals),
            ExistingOp::Note(note) => self.note(run, note, totals),
            ExistingOp::Protect(protection) => {
                self.edit.protect(protection);
                Ok(())
            }
            ExistingOp::Unprotect => {
                self.edit.unprotect();
                Ok(())
            }
        }
    }

    /// What the sheet holds, for [`Totals::remove`] when the session deletes
    /// it.
    pub(super) fn held(&self) -> Held {
        Held {
            merges: self.merges.count(),
            column_runs: self.widths.len(),
            sheets_with_rows: self.rows.held(),
            row_heights: self.heights.len(),
            tables: self.tables.count(),
            table_columns: self.tables.column_count(),
            links: self.links.held.count(),
            notes: self.notes.held.count(),
            held_text: self.links.held.bytes() + self.notes.held.bytes(),
        }
    }
}

#[cfg(test)]
mod tests;
