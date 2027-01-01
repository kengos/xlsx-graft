//! [`ExistingOp`]: the content ops a sheet the workbook had takes, and
//! [`accepted`], which refuses the ones it cannot take.

use crate::write::content_op::{CellOp, ContentOp, HyperlinkOp, NoteOp, TableOp};
use crate::write::links::{Link, Refused};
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
    /// `autoFilter`: the range, or no filter.
    AutoFilter(Option<CellRange>),
    /// `addTable`.
    AddTable(TableOp),
    /// `hyperlink`.
    Hyperlink(Link),
    /// `note`.
    Note(NoteOp),
    /// `protectSheet`.
    Protect(SheetProtection),
    /// `unprotectSheet`.
    Unprotect,
}

/// The op `op` as an [`ExistingOp`], or, for an op a sheet the workbook had
/// refuses before the session reads its part, the place in the op, the
/// reason and the hint: `rows` writes only to a sheet the session added, and a sheet that
/// is not a worksheet has no cells, rows or layout (`worksheet` is `false`). `strict`
/// is whether the workbook is Strict, which takes no note. `link`
/// looks up where a link goes in the workbook, for a worksheet.
pub(in super::super) fn accepted(
    op: ContentOp,
    (worksheet, strict): (bool, bool),
    link: impl FnOnce(HyperlinkOp) -> Result<Link, Refused>,
) -> Result<ExistingOp, Refused> {
    match op {
        ContentOp::Rows(_) => Err(("/sheet", OpRefusal::RowsOnExistingSheet, "")),
        _ if !worksheet => Err(("/sheet", OpRefusal::NotWorksheet, "")),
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
        ContentOp::AutoFilter(range) => Ok(ExistingOp::AutoFilter(range)),
        ContentOp::AddTable(table) => Ok(ExistingOp::AddTable(table)),
        ContentOp::Hyperlink(given) => link(given).map(ExistingOp::Hyperlink),
        ContentOp::Note(_) if strict => Err(("/op", OpRefusal::NoteInStrict, "")),
        ContentOp::Note(note) => Ok(ExistingOp::Note(note)),
        ContentOp::Protect(protection) => Ok(ExistingOp::Protect(protection)),
        ContentOp::Unprotect => Ok(ExistingOp::Unprotect),
    }
}

#[cfg(test)]
mod tests;
