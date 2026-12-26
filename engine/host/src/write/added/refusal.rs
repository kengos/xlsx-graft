//! [`AddedOp`]: the content ops a sheet the session added takes, and
//! [`accepted`], which refuses the ones it cannot take.

use crate::write::content_op::{CellOp, ContentOp, FormatOp, ValidationOp};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetProtection};

/// A content op that a sheet the session added takes.
pub(in super::super) enum AddedOp {
    /// `rows`: the bytes of the line.
    Rows(Vec<u8>),
    /// `cell`.
    Cell(CellOp),
    /// `merge`.
    Merge(CellRange),
    /// `columnWidth`: the first column, the last column and the width the
    /// columns from the first to the last are given.
    ColumnWidth(u16, u16, f64),
    /// `freezePanes`.
    Freeze(FrozenPanes),
    /// `protectSheet`.
    Protect(SheetProtection),
    /// `dataValidation`.
    DataValidation(ValidationOp),
    /// `conditionalFormat`.
    ConditionalFormat(FormatOp),
}

/// The op `op` as an [`AddedOp`], or, for an op a sheet the session added
/// refuses, the pointer of what is refused, the refusal and the hint.
pub(in super::super) fn accepted(
    op: ContentOp,
) -> Result<AddedOp, (&'static str, OpRefusal, &'static str)> {
    match op {
        ContentOp::Rows(line) => Ok(AddedOp::Rows(line)),
        ContentOp::AppendRows(_) | ContentOp::ReplaceRows(_) => {
            Err(("/sheet", OpRefusal::RowsOnAddedSheet, "rows"))
        }
        ContentOp::Cell(cell) if cell.replace_format => {
            Err(("/replaceFormat", OpRefusal::FormatReplaceOnAddedSheet, ""))
        }
        ContentOp::Cell(cell) => Ok(AddedOp::Cell(cell)),
        ContentOp::Merge { clear_values, .. } if clear_values => {
            Err(("/clearValues", OpRefusal::ClearOnAddedSheet, ""))
        }
        ContentOp::Merge { range, .. } => Ok(AddedOp::Merge(range)),
        ContentOp::Unmerge(_) => Err(("/op", OpRefusal::UnmergeOnAddedSheet, "")),
        ContentOp::RowHeight { .. } => Err(("/op", OpRefusal::RowHeightOnAddedSheet, "height")),
        ContentOp::Unprotect => Err(("/op", OpRefusal::UnprotectOnAddedSheet, "")),
        ContentOp::ColumnWidth { width: None, .. } => {
            Err(("/width", OpRefusal::WidthResetOnAddedSheet, ""))
        }
        ContentOp::ColumnWidth {
            first,
            last,
            width: Some(width),
        } => Ok(AddedOp::ColumnWidth(first, last, width)),
        ContentOp::Freeze(panes) => Ok(AddedOp::Freeze(panes)),
        ContentOp::Protect(protection) => Ok(AddedOp::Protect(protection)),
        ContentOp::DataValidation(rule) => Ok(AddedOp::DataValidation(rule)),
        ContentOp::ConditionalFormat(rule) => Ok(AddedOp::ConditionalFormat(rule)),
        ContentOp::RemoveDataValidation(_) => {
            Err(("/op", OpRefusal::RemoveDataValidationOnAddedSheet, ""))
        }
        ContentOp::RemoveConditionalFormat(_) => {
            Err(("/op", OpRefusal::RemoveConditionalFormatOnAddedSheet, ""))
        }
    }
}
