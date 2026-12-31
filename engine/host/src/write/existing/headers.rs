//! `header_refusal`: the refusal of an op that would write a value to the
//! header rows of a table of a worksheet the workbook had, for the `cell` and
//! `replaceRows` ops of an [`ExistingSheet`](super::ExistingSheet), and
//! [`cleared_header`], that of a `merge` with `clearValues`. Excel
//! repairs a table whose header cell holds a value other than the name of its
//! column, so such a write is `table_header`, with the `ref` of the table as
//! its hint, or the range of the header for a table that an `addTable` op adds,
//! whose last row is not known before the session saves.

use crate::write::op_run::Run;
use crate::write::stop::Stop;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, SheetTable};

/// The header rows of a table of a sheet, and the range that a refusal of a
/// value written to them gives as its hint.
#[derive(Debug, Clone, Copy)]
pub(super) struct Header {
    /// The cells of the header rows.
    pub(super) cells: CellRange,
    /// The range the hint gives.
    pub(super) hint: CellRange,
}

/// The header rows of the tables `tables` that have them, each with the `ref`
/// of its table as the hint.
pub(super) fn headers_of(tables: &[SheetTable]) -> Vec<Header> {
    let of = |found: &SheetTable| {
        found.header.map(|cells| Header {
            cells,
            hint: found.table,
        })
    };
    tables.iter().filter_map(of).collect()
}

/// Returns `table_header` for the op `run` when `at` (`Some`: the cell the op
/// writes) is in one of `headers`, or, when `at` is
/// `None` (the op replaces every row of the sheet), when `headers` is not
/// empty. The refusal is at `pointer`, with the hint of the header that holds
/// `at`, or of the first of `headers`.
///
/// # Errors
///
/// `table_header` as above.
pub(super) fn header_refusal(
    headers: &[Header],
    at: Option<CellRef>,
    run: &Run<'_>,
    pointer: &str,
) -> Result<(), Stop> {
    refusal_for(
        match at {
            Some(at) => headers.iter().find(|found| covers(found.cells, at)),
            None => headers.first(),
        },
        run,
        pointer,
    )
}

/// Returns `table_header` at `/range` for the `merge` op with `clearValues`
/// `run` when a cell of `range` that it clears, one other than the top-left
/// one, is in one of `headers`.
///
/// # Errors
///
/// `table_header` as above, with the hint of the first such header.
pub(super) fn cleared_header(
    headers: &[Header],
    range: CellRange,
    run: &Run<'_>,
) -> Result<(), Stop> {
    let kept = (range.first().column(), range.first().row());
    let cleared = headers.iter().find(|found| {
        let (first, last) = (found.cells.first(), found.cells.last());
        // The corners of the cells that the header and the range share.
        let left = first.column().max(range.first().column());
        let top = first.row().max(range.first().row());
        let right = last.column().min(range.last().column());
        let bottom = last.row().min(range.last().row());
        let shared = left <= right && top <= bottom;
        // The cell kept is the top-left one of the range, so when it is also
        // the bottom-right one of the cells shared, it is the only one shared.
        shared && (right, bottom) != kept
    });
    refusal_for(cleared, run, "/range")
}

/// `table_header` at `pointer` of the op `run` for the header `found`.
fn refusal_for(found: Option<&Header>, run: &Run<'_>, pointer: &str) -> Result<(), Stop> {
    found.map_or(Ok(()), |found| {
        let (reason, hint) = (OpRefusal::TableHeader, found.hint.to_string());
        Err(Stop::refused(run.line, run.op, pointer, reason, &hint))
    })
}

/// Whether `at` is a cell of `range`.
fn covers(range: CellRange, at: CellRef) -> bool {
    let (first, last) = (range.first(), range.last());
    (first.column()..=last.column()).contains(&at.column())
        && (first.row()..=last.row()).contains(&at.row())
}
