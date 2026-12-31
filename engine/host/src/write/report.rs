//! [`WriteReport`]: the result of a write session, and the JSON every host
//! prints it as.
//!
//! ```json
//! {
//!   "ok": false,
//!   "failOn": "error",
//!   "counts": { "error": 1, "warn": 0, "notice": 0 },
//!   "carriedCounts": { "error": 0, "warn": 0, "notice": 0 },
//!   "error": null,
//!   "diagnostics": [ { "code": "op_invalid", "severity": "error" } ],
//!   "carriedDiagnostics": [],
//!   "stylesPart": { "cellFormats": 1240, "cellFormatsAdded": 37 },
//!   "sheets": [
//!     { "name": "Data", "added": true, "firstRow": 1, "lastRow": 5, "rowsOp": null },
//!     { "name": "Ledger", "added": false, "firstRow": 341, "lastRow": 345, "rowsOp": "appendRows" },
//!     { "name": "Notes", "added": false, "firstRow": null, "lastRow": null, "rowsOp": null }
//!   ]
//! }
//! ```
//!
//! The keys of a [`Report`](crate::Report), then `carriedDiagnostics`: the
//! findings of the workbook written that the input workbook had too. A session
//! writes no workbook when its result is not `ok`.
//!
//! `diagnostics` lists what the session found, then what the write introduced
//! into the workbook written (see the module documentation of
//! [`write`](super)); `counts` counts that whole list. `carriedCounts` counts
//! `carriedDiagnostics`, which is empty when the workbook written was not
//! verified (an invalid op, an input that cannot be read, findings of the
//! session that reach `failOn`). The session and the verification each keep at
//! most `maxDiagnostics` findings, so `diagnostics` may hold more than
//! `maxDiagnostics`.
//!
//! `stylesPart` counts the cell formats (`xf` elements of `cellXfs`) of the
//! styles part (`xl/styles.xml`) of the workbook written: `cellFormats` is how
//! many it has, and `cellFormatsAdded` is that number less the number the
//! workbook had before the session (for a created workbook, the built-in blank
//! one). A workbook that has no styles part has 0 cell formats; one that is
//! given the built-in styles part because an op used a style has all the
//! built-in part's cell formats counted as added. The key is always there,
//! after `carriedDiagnostics` and before `sheets`. It is `null` when the result
//! is not `ok` and when the styles part of a result that is `ok` cannot be read
//! to count its cell formats, and never changes `ok`.
//!
//! The numbers are those of `xl/styles.xml`, not of the `style` ops: a
//! `style` that no op used adds nothing, two styles that are the same cell
//! format add one, and a style used on an existing cell (a later op) lays over
//! that cell's format, so the cell formats added can be more than the styles
//! declared. A caller that watches the limit of cell formats Excel opens
//! (65,490) tests the total, and `null` is smaller than any number in `jq`, so
//! the test has to look at `ok` too:
//!
//! ```text
//! jq -e '.ok and .stylesPart.cellFormats < 60000'
//! ```
//!
//! A number for another list of the styles part follows the same rule, and
//! only for a list the writer limits (`fonts`, `numberFormats`): it is the
//! list's name and `<list>Added`, as the names of `StyleKind` are written.
//!
//! `sheets` lists the sheets of the workbook written, in their order and
//! hidden ones included, each as an object with its `name`, `added` (the
//! session added the sheet), `firstRow` and `lastRow`, and `rowsOp`. It is
//! empty when the result is not `ok`, and when the workbook part of an opened
//! workbook cannot be read and no sheet op was given.
//!
//! `firstRow` and `lastRow` are the first and last row with a cell or a height
//! that the session wrote to the sheet (a row with only a height counts). For a
//! sheet the session added they are the rows of `rows` and `cell` ops; for a
//! sheet the workbook had, the rows of `appendRows` and `replaceRows` ops (the
//! cells and heights that `cell` and `rowHeight` ops write to such a sheet are
//! not counted). Both are `null` when the session wrote no row to the sheet.
//! They are not the extent of the sheet: after `appendRows` the rows above
//! `firstRow` are still in the sheet, and after `appendRows` or `replaceRows`,
//! `lastRow` is also the last row of the sheet. `rowsOp` is the name of the op,
//! `"appendRows"` or `"replaceRows"`, when one named a sheet the workbook had
//! (also when it wrote no row, so the entry of a sheet a `replaceRows` emptied
//! differs from the entry of a sheet no op named), and `null` for every other
//! sheet; `null` does not mean that the sheet is unchanged.

use crate::failure::Failure;
use crate::report::{Counts, FailOn, Report};
use serde::Serialize;
use xlsx_graft_diagnostics::{Diagnostics, Record};

/// The result of a write session.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteReport {
    /// A workbook was written, no finding of the session and no finding the
    /// write introduced is as strong as `fail_on` (an error always is), the
    /// check left out no finding that strong past `maxDiagnostics`, and
    /// `error` is `None`.
    pub ok: bool,
    /// How strict this result is: the stricter of the policy and the rules.
    pub fail_on: FailOn,
    /// How many of each severity `diagnostics` lists.
    pub counts: Counts,
    /// How many of each severity `carried_diagnostics` lists.
    pub carried_counts: Counts,
    /// Why the engine could not read the input or write the output, when it
    /// could not.
    pub error: Option<Failure>,
    /// Every problem found by the session, in the order found, then the
    /// problems the write introduced into the workbook written.
    pub diagnostics: Vec<Record>,
    /// The findings of the workbook written that the input workbook had too;
    /// empty when the workbook written was not verified.
    pub carried_diagnostics: Vec<Record>,
    /// The cell formats of the styles part of the workbook written; `None`
    /// (`null`) when the result is not `ok` and when the styles part cannot be
    /// read to count them.
    pub styles_part: Option<StylesPartReport>,
    /// The sheets of the workbook written, in their order.
    pub sheets: Vec<SheetEntry>,
}

/// The cell formats of the styles part of the workbook a session wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StylesPartReport {
    /// How many cell formats (`xf` in `cellXfs`) the styles part has; 0 for a
    /// workbook with no styles part.
    pub cell_formats: u32,
    /// `cell_formats` less how many the workbook had before the session.
    pub cell_formats_added: u32,
}

/// The op, `appendRows` or `replaceRows`, that named a sheet the workbook had.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RowsOp {
    /// `appendRows`: the rows follow the rows of the sheet.
    AppendRows,
    /// `replaceRows`: the rows replace the rows of the sheet.
    ReplaceRows,
}

/// A sheet of the workbook a session wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetEntry {
    /// The sheet's name.
    pub name: String,
    /// Whether the session added the sheet.
    pub added: bool,
    /// The first row with a cell or a height that the session wrote to the
    /// sheet (a row with neither is not written): the rows of `rows` and
    /// `cell` ops for a sheet the session added, the rows of `appendRows` and
    /// `replaceRows` ops for a sheet the workbook had (its `cell` and
    /// `rowHeight` ops are not counted). `None` when no row was written. It is
    /// not the extent of the sheet: after `appendRows` the rows above it are in
    /// the sheet too.
    pub first_row: Option<u32>,
    /// The last row written to the sheet, as `first_row` is the first. After
    /// `appendRows` or `replaceRows` it is also the last row of the sheet.
    pub last_row: Option<u32>,
    /// The op, `appendRows` or `replaceRows`, that named a sheet the workbook
    /// had, also when it wrote no row; `None` for a sheet the session added
    /// and for a sheet no `appendRows` or `replaceRows` op named. `None` does
    /// not say that the sheet is unchanged.
    pub rows_op: Option<RowsOp>,
}

impl SheetEntry {
    /// A sheet the workbook had before the session; `rows` is the
    /// `appendRows` or `replaceRows` op that named it, with the first and last
    /// row the op wrote (`None` for no row), when such an op named it.
    pub(super) fn existing(name: String, rows: Option<(RowsOp, Option<(u32, u32)>)>) -> Self {
        let written = rows.and_then(|(_, written)| written);
        Self {
            name,
            added: false,
            first_row: written.map(|(first, _)| first),
            last_row: written.map(|(_, last)| last),
            rows_op: rows.map(|(op, _)| op),
        }
    }

    /// A sheet the session added, to which it wrote the rows `first` to
    /// `last` (`None` for no row).
    pub(super) fn added(name: String, rows: Option<(u32, u32)>) -> Self {
        Self {
            name,
            added: true,
            first_row: rows.map(|(first, _)| first),
            last_row: rows.map(|(_, last)| last),
            rows_op: None,
        }
    }
}

impl WriteReport {
    /// The result of a session that gave `diagnostics`, stopped by `error`
    /// when it was, and wrote a workbook when `wrote`.
    pub(super) fn finished(
        diagnostics: Diagnostics,
        fail_on: FailOn,
        error: Option<Failure>,
        wrote: bool,
    ) -> Self {
        let failed = reaches_fail_on(&diagnostics, fail_on) || error.is_some() || !wrote;
        Self::of(!failed, fail_on, error, diagnostics.finish())
    }

    /// The result of a session that ended because the findings of its input
    /// workbook could not be computed: `report` as the host gives it (the
    /// carried lists are empty, as for a session that wrote nothing).
    pub(super) fn from_report(report: Report) -> Self {
        let Report {
            ok,
            fail_on,
            error,
            diagnostics,
            ..
        } = report;
        Self::of(ok, fail_on, error, diagnostics)
    }

    /// The result of a session whose rules were not valid: never `ok`.
    pub(super) fn refused(diagnostics: Vec<Record>, fail_on: FailOn) -> Self {
        Self::of(false, fail_on, None, diagnostics)
    }

    /// The result of a session that could not start because the policy
    /// file, which the caller of the session reads, could not be read: not
    /// `ok`, no diagnostic, and `error` an `io` failure saying `message`.
    #[must_use]
    pub fn io_failure(message: String, fail_on: FailOn) -> Self {
        Self::of(false, fail_on, Some(Failure::io(message)), Vec::new())
    }

    fn of(ok: bool, fail_on: FailOn, error: Option<Failure>, diagnostics: Vec<Record>) -> Self {
        Self {
            ok,
            fail_on,
            counts: Counts::tally(&diagnostics),
            carried_counts: Counts::default(),
            error,
            diagnostics,
            carried_diagnostics: Vec::new(),
            styles_part: None,
            sheets: Vec::new(),
        }
    }

    /// The result with `sheets` as its `sheets` and `styles_part` as its
    /// `stylesPart`, when it is `ok`; a result that is not `ok` lists no sheet
    /// and has no styles part.
    pub(super) fn described(
        mut self,
        sheets: Vec<SheetEntry>,
        styles_part: Option<StylesPartReport>,
    ) -> Self {
        if self.ok {
            self.sheets = sheets;
            self.styles_part = styles_part;
        }
        self
    }

    /// The result as the JSON every host prints, in one line.
    ///
    /// # Errors
    ///
    /// Never in practice: every field serializes. `serde_json`'s own error
    /// is returned rather than hidden.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string(self)
    }
}

/// Whether `diagnostics` hold a finding as strong as `fail_on` says fails a
/// session: an error, or a warning when `fail_on` is `warn`. A session whose
/// diagnostics meet it is not `ok`, and writes no workbook.
pub(super) fn reaches_fail_on(diagnostics: &Diagnostics, fail_on: FailOn) -> bool {
    diagnostics.has_errors() || (fail_on == FailOn::Warn && diagnostics.has_warnings())
}

mod verified;

#[cfg(test)]
mod tests;
