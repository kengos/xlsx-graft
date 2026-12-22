//! [`ExistingOp`]: the content ops a sheet the workbook had takes, and
//! [`accepted`], which refuses the ones it cannot take.

use crate::write::content_op::{CellOp, ContentOp, FormatOp, ValidationOp};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetProtection};

/// A content op that a sheet the workbook had takes.
pub(in super::super) enum ExistingOp {
    /// `cell`: written as `cells.rs` says.
    Cell(CellOp),
    /// `appendRows`: the bytes of the line.
    AppendRows(Vec<u8>),
    /// `replaceRows`: the bytes of the line.
    ReplaceRows(Vec<u8>),
    /// `merge` without `clearValues`.
    Merge(CellRange),
    /// `merge` with `clearValues`.
    ClearMerge(CellRange),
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
    /// `dataValidation`.
    DataValidation(ValidationOp),
    /// `conditionalFormat`.
    ConditionalFormat(FormatOp),
    /// `removeDataValidation`: the range whose data validations are removed.
    RemoveDataValidation(CellRange),
    /// `removeConditionalFormat`: the range whose conditional formats are
    /// removed.
    RemoveConditionalFormat(CellRange),
}

/// The op `op` as an [`ExistingOp`], or, for an op a sheet the workbook had
/// refuses before the session reads its part, the place in the op and the
/// reason: `rows` writes only to a sheet the session added, and a sheet that
/// is not a worksheet has no cells, rows or layout (`worksheet` is `false`).
pub(in super::super) fn accepted(
    op: ContentOp,
    worksheet: bool,
) -> Result<ExistingOp, (&'static str, OpRefusal)> {
    match op {
        ContentOp::Rows(_) => Err(("/sheet", OpRefusal::RowsOnExistingSheet)),
        _ if !worksheet => Err(("/sheet", OpRefusal::NotWorksheet)),
        ContentOp::AppendRows(line) => Ok(ExistingOp::AppendRows(line)),
        ContentOp::ReplaceRows(line) => Ok(ExistingOp::ReplaceRows(line)),
        ContentOp::Cell(cell) => Ok(ExistingOp::Cell(cell)),
        ContentOp::Merge {
            range,
            clear_values: true,
        } => Ok(ExistingOp::ClearMerge(range)),
        ContentOp::Merge { range, .. } => Ok(ExistingOp::Merge(range)),
        ContentOp::Unmerge(range) => Ok(ExistingOp::Unmerge(range)),
        ContentOp::ColumnWidth { first, last, width } => {
            Ok(ExistingOp::ColumnWidth { first, last, width })
        }
        ContentOp::RowHeight { row, height } => Ok(ExistingOp::RowHeight { row, height }),
        ContentOp::Freeze(panes) => Ok(ExistingOp::Freeze(panes)),
        ContentOp::Protect(protection) => Ok(ExistingOp::Protect(protection)),
        ContentOp::Unprotect => Ok(ExistingOp::Unprotect),
        ContentOp::DataValidation(rule) => Ok(ExistingOp::DataValidation(rule)),
        ContentOp::ConditionalFormat(rule) => Ok(ExistingOp::ConditionalFormat(rule)),
        ContentOp::RemoveDataValidation(range) => Ok(ExistingOp::RemoveDataValidation(range)),
        ContentOp::RemoveConditionalFormat(range) => Ok(ExistingOp::RemoveConditionalFormat(range)),
    }
}

#[cfg(test)]
mod tests;
