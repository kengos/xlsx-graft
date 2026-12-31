//! `header_refusal`: the refusal of a `cell` op of an
//! [`ExistingSheet`](super::ExistingSheet) that would write a value to the header
//! rows of a table the worksheet had, and of a `replaceRows` op for a sheet whose
//! table cannot take other rows. Excel repairs a table whose header cell holds a
//! value other than the name of its column, so such a write is `table_header`,
//! with the `ref` of the table as its hint.

use crate::write::op_run::Run;
use crate::write::stop::Stop;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, TableHeader};

/// The table of `headers` whose header rows hold the cell `at`.
pub(super) fn header_at(headers: &[TableHeader], at: CellRef) -> Option<&TableHeader> {
    headers.iter().find(|found| covers(found.header, at))
}

/// Refuses the op `run`, at `pointer`, when `found` is the header of a table it
/// may not write to.
///
/// # Errors
///
/// `table_header`, with the `ref` of the table as the hint.
pub(super) fn header_refusal(
    found: Option<&TableHeader>,
    run: &Run<'_>,
    pointer: &str,
) -> Result<(), Stop> {
    found.map_or(Ok(()), |found| {
        let hint = found.table.to_string();
        let reason = OpRefusal::TableHeader;
        Err(Stop::refused(run.line, run.op, pointer, reason, &hint))
    })
}

/// Whether `at` is a cell of `range`.
fn covers(range: CellRange, at: CellRef) -> bool {
    let (first, last) = (range.first(), range.last());
    (first.column()..=last.column()).contains(&at.column())
        && (first.row()..=last.row()).contains(&at.row())
}
