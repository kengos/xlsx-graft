//! `header_refusal`: the refusal of an op that would write a value to the
//! header rows of a table of a worksheet the workbook had, for the `cell` and
//! `replaceRows` ops of an [`ExistingSheet`](super::ExistingSheet). Excel
//! repairs a table whose header cell holds a value other than the name of its
//! column, so such a write is `table_header`, with the `ref` of the table as
//! its hint.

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
    let found = match at {
        Some(at) => headers.iter().find(|found| covers(found.cells, at)),
        None => headers.first(),
    };
    found.map_or(Ok(()), |found| {
        let hint = found.hint.to_string();
        Err(Stop::refused(
            run.line,
            run.op,
            pointer,
            OpRefusal::TableHeader,
            &hint,
        ))
    })
}

/// Whether `at` is a cell of `range`.
fn covers(range: CellRange, at: CellRef) -> bool {
    let (first, last) = (range.first(), range.last());
    (first.column()..=last.column()).contains(&at.column())
        && (first.row()..=last.row()).contains(&at.row())
}
