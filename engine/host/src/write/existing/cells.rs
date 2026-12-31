//! The `cell` op of an [`ExistingSheet`]: one cell of a worksheet the workbook
//! had, written as a tagged cell of a row is (`value` or another tag, and
//! `style`), at `at`.
//!
//! - A tag (`{"value": 42}`, `{"string": "x"}`, `{"formula": "SUM(A1:A3)"}`,
//!   and `{"value": null}`, which empties the cell) writes the cell's value
//!   and keeps the cell's format. Any value written to a sheet the workbook
//!   had asks for the workbook to be calculated when it is opened, as a
//!   formula does (see `Book::recalculate`); an op with a `style` and no tag
//!   does not. The cell's formula, cached value and other attributes are not
//!   kept.
//! - A `style` with no tag changes the cell's format and nothing else. The
//!   style is laid over the cell's format ("overlaid"): what the style states
//!   (a font's bold, a fill, a number format) replaces the same in the
//!   format, and what it leaves out stays. Several ops on one cell lay their
//!   styles over each other in the order of the ops (`Style::overlaid_by`),
//!   and one cell format is added for the result: the cell format a part
//!   already has that is equal is used. The format the styles are laid over,
//!   the base, is the cell's `s` in the part as it was read (0 for a cell the
//!   part lacks or that has no `s`; the format of the row or the column is
//!   not read), or the format of an earlier `replaceFormat` op of the session
//!   for that cell. The overlays are resolved when the session saves, in the
//!   order of the parts of the worksheets and then of the cells (by row, then
//!   by column), and the first the styles part refuses is the one reported,
//!   at the line of the last op that overlaid a style on its cell, at
//!   `/style`.
//! - `replaceFormat: true` gives the cell the format the `style` makes of the
//!   default cell format (0), as the cell of a sheet the session added has,
//!   in place of the cell's format; it needs a `style` (`required`, with the
//!   hint `style`, otherwise). It also discards the styles earlier ops laid
//!   over the cell, and a later overlay is laid over the format it gave.
//! - The faults of the value are those of a cell of a row (`op_invalid`, with
//!   the reasons `engine/reference/pages/rows-json.md` gives), a `style` no op declared is
//!   `style_undeclared`, a date that has no serial date-time is
//!   `date_out_of_range`, and a string past 32,767 UTF-16 code units is cut
//!   and reported as `cell_truncated`.
//! - A value written to a cell that a formula of the part owns (the cell of a
//!   shared formula that has the `ref`, a cell of an array formula's `ref`
//!   other than its top-left cell, a cell of a data table's `ref`) is found
//!   when the engine writes the worksheet, after the session saved: it is
//!   `cell_in_formula` (hint: the formula's range) at the `/at` of the line
//!   of the last op that wrote a value to that cell. The error the engine
//!   returns is the first it finds in the order of the parts and of the rows,
//!   so it is not always the one of the earliest line. A style alone is not
//!   refused.
//! - A value written to a cell of the header rows of a table of the sheet is
//!   `table_header` (hint: the table's `ref`) at the `/at` of the op, when the
//!   op is applied (`headers.rs`), and so is one written to the header of a
//!   table that an earlier `addTable` op added (hint: the range of the header). It is reported after the faults of the
//!   cell that are found when the cell is read (`required`, `op_invalid`,
//!   `style_undeclared`, the refusals of the styles part), so an op with such a
//!   fault is reported as that fault. A `style` alone, with or without
//!   `replaceFormat`, writes no value and is not refused.

use super::headers::{header_at, header_refusal};
use super::tables::added_header_refusal;
use super::{ExistingOp, ExistingSheet, engine};
use crate::rows::Lookups;
use crate::rows::cell::decode;
use crate::rows::raw::RawCell;
use crate::write::content_op::CellOp;
use crate::write::fields::OpFault;
use crate::write::op_run::{Cut, Run};
use crate::write::rows_fault;
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use xlsx_graft_cell::{CellValue, Written};
use xlsx_graft_diagnostics::{OpReason, OpRefusal};
use xlsx_graft_style::Style;
use xlsx_graft_write::sheet::{CellValueReason, SheetError};

/// An op that wrote a value to a cell: its line and its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct Writer {
    pub(in super::super) line: u64,
    pub(in super::super) op: &'static str,
}

/// The style the `cell` op `op` lays over its cell's format: the one its
/// `style` names when an op declared it and the op does not replace the
/// format. `None` for every other op.
pub(in super::super) fn overlay_of(op: &ExistingOp, styles: &Styles) -> Option<Style> {
    let ExistingOp::Cell(cell) = op else {
        return None;
    };
    let name = cell.tagged.get("style")?.as_str()?;
    styles
        .declared(name)
        .filter(|_| !cell.replace_format)
        .cloned()
}

impl ExistingSheet<'_> {
    /// Applies the `cell` op `op` of `run`. `lookups` gives the cell format of
    /// a style name, and `overlay` is what [`overlay_of`] returns for the op: a style that is
    /// laid over the cell's format is not given a cell format now (the styles
    /// part is not opened for it), and the lookups the op is read with say it
    /// is declared by giving the cell format 0.
    ///
    /// # Errors
    ///
    /// `rows_replaced` after a `replaceRows` op and `row_in_appended_rows` for
    /// a row that is not above the first row an `appendRows` op wrote (see
    /// `rows.rs`);
    /// `required` (hint `style`) for `replaceFormat` with no `style`;
    /// `op_invalid` for what the cell holds that is not valid (a `style` that
    /// is not a string included) and `style_undeclared` for a `style` no
    /// earlier op declared; then `table_header` for an op that writes a value
    /// (a tag, with or without `replaceFormat`) to a cell of the header rows
    /// of a table of the sheet (`headers.rs`), so an op that is not valid is
    /// reported as that fault and not as `table_header`; for a
    /// `replaceFormat` op, the refusals of the styles part when
    /// it is opened or takes no more cell formats (`styles_missing_strict`,
    /// `relationships_unknown`, `style_items_too_many`); `date_out_of_range`
    /// for a date the date system cannot hold; the failure of the engine for
    /// any other value it refuses.
    pub(super) fn cell(
        &mut self,
        run: &mut Run<'_>,
        op: CellOp,
        (lookups, overlay): (&Lookups<'_>, Option<&Style>),
    ) -> Result<(), Stop> {
        self.rows.refusal(run, op.at.row(), ("", "/at"))?;
        let tagged = op.tagged.as_object();
        let tag = tagged.is_some_and(|keys| keys.keys().any(|key| key != "style"));
        self.edited = true;
        let declared = |_: &str| overlay.map(|_| 0);
        let overlaid = Lookups {
            style: &declared,
            dynamic_array: lookups.dynamic_array,
            formula_results: lookups.formula_results,
        };
        let reading = if op.replace_format {
            lookups
        } else {
            &overlaid
        };
        let has_style = tagged.is_some_and(|keys| keys.contains_key("style"));
        if op.replace_format && !has_style {
            let fault = OpFault::at(OpReason::Required, "", "style");
            return Err(Stop::in_op(run.line, run.op, fault));
        }
        let invalid = |fault| Stop::in_op(run.line, run.op, rows_fault::of_cell(&fault));
        let raw = RawCell::of(&op.tagged);
        let decoded = decode(&raw, None, op.at, reading).map_err(invalid)?;
        let (style, value) = decoded.unwrap_or((None, CellValue::Empty));
        let replacement = if op.replace_format { style } else { None };
        if tag {
            header_refusal(header_at(self.edit.table_headers(), op.at), run, "/at")?;
            added_header_refusal(self.tables.header_at(op.at), run, "/at")?;
            let written = (self.edit)
                .set_cell(op.at, &value, replacement, self.system)
                .map_err(|error| cell_stop(error, run))?;
            if written == Written::Truncated {
                // A formula cell is cut only in its `result`, the one string
                // it holds that is not limited to 8,192 units on its own.
                let formula = matches!(value, CellValue::Formula { .. });
                run.cuts.push(Cut {
                    pointer: String::from(if formula { "/result" } else { "" }),
                    place: op.at,
                });
            }
            let writer = Writer {
                line: run.line,
                op: "cell",
            };
            self.writers.insert(op.at, writer);
            run.formulas = true;
        } else if let Some(format) = replacement {
            engine(self.edit.set_cell_style(op.at, format))?;
        }
        if let Some(format) = replacement {
            self.formats.replace(op.at, format);
        } else if let Some(style) = overlay {
            self.formats.overlay(op.at, style, run.line);
        }
        Ok(())
    }
}

/// The `Stop` for the error `error` of writing the cell of a `cell` op.
fn cell_stop(error: SheetError, run: &Run<'_>) -> Stop {
    match error {
        SheetError::CellValue {
            reason: CellValueReason::DateOutOfRange,
            ..
        } => Stop::refused(run.line, run.op, "", OpRefusal::DateOutOfRange, ""),
        other => Stop::io(other.to_string()),
    }
}

#[cfg(test)]
mod tests;
