//! [`ExistingOp`]: the content ops a sheet the workbook had takes, and
//! [`accepted`], which refuses the ones it cannot take.

use crate::write::content_op::{CellOp, ContentOp};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetProtection};

/// A content op that a sheet the workbook had takes.
pub(in super::super) enum ExistingOp {
    /// `cell`: written as `cells.rs` says.
    Cell(CellOp),
    /// `merge` without `clearValues`.
    Merge(CellRange),
    /// `unmerge`.
    Unmerge(CellRange),
    /// `columnWidth`: the columns from `first` to `last` are given `width`, or
    /// none when it is `None`.
    ColumnWidth {
        first: u16,
        last: u16,
        width: Option<f64>,
    },
    /// `rowHeight`: the row `row` is given `height`, or none when it is
    /// `None`.
    RowHeight { row: u32, height: Option<f64> },
    /// `freezePanes`.
    Freeze(FrozenPanes),
    /// `protectSheet`.
    Protect(SheetProtection),
    /// `unprotectSheet`.
    Unprotect,
}

/// The op `op` as an [`ExistingOp`], or, for an op a sheet the workbook had
/// refuses before the session reads its part, the place in the op and the
/// reason: `rows` writes only to a sheet the session added, a sheet that is
/// not a worksheet has no cells or layout (`worksheet` is `false`), and
/// `merge` with `clearValues` clears values.
pub(in super::super) fn accepted(
    op: ContentOp,
    worksheet: bool,
) -> Result<ExistingOp, (&'static str, OpRefusal)> {
    match op {
        ContentOp::Rows(_) => Err(("/sheet", OpRefusal::RowsOnExistingSheet)),
        _ if !worksheet => Err(("/sheet", OpRefusal::NotWorksheet)),
        ContentOp::Cell(cell) => Ok(ExistingOp::Cell(cell)),
        ContentOp::Merge {
            clear_values: true, ..
        } => Err(("/clearValues", OpRefusal::SheetNotAdded)),
        ContentOp::Merge { range, .. } => Ok(ExistingOp::Merge(range)),
        ContentOp::Unmerge(range) => Ok(ExistingOp::Unmerge(range)),
        ContentOp::ColumnWidth { first, last, width } => {
            Ok(ExistingOp::ColumnWidth { first, last, width })
        }
        ContentOp::RowHeight { row, height } => Ok(ExistingOp::RowHeight { row, height }),
        ContentOp::Freeze(panes) => Ok(ExistingOp::Freeze(panes)),
        ContentOp::Protect(protection) => Ok(ExistingOp::Protect(protection)),
        ContentOp::Unprotect => Ok(ExistingOp::Unprotect),
    }
}

#[cfg(test)]
mod tests;
