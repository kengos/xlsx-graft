//! [`RowsWritten`]: what the rows of the `appendRows` and `replaceRows` ops of a
//! sheet are when the session saves, once [`SheetRows::finish`] gave them to its
//! edit.

use super::super::engine;
use super::SheetRows;
use crate::write::report::RowsOp;
use crate::write::row_stream::{Maker, Stream};
use crate::write::stop::Stop;
use crate::write::tables::WrittenCells;
use xlsx_graft_write::SpooledRows;
use xlsx_graft_write::sheet::SheetEdit;

/// The rows the `appendRows` or `replaceRows` ops wrote to a sheet, when the
/// session saves: the op that named the sheet, and the first and last row
/// written (`None` for no row).
pub(in crate::write) struct RowsWritten {
    pub(in crate::write) op: RowsOp,
    pub(in crate::write) rows: Option<(u32, u32)>,
    /// The line of the first of the ops.
    pub(in super::super) line: u64,
    /// Where their cells are, `None` for no cell.
    pub(in super::super) cells: Option<WrittenCells>,
    /// The texts of the cells of the header row of the table that takes the rows
    /// of `replaceRows`; empty when there is no such table or the ops gave no such
    /// row.
    pub(in super::super) header: Vec<Option<String>>,
}

impl SheetRows<'_> {
    /// Gives the rows to `edit`, as the session saves: the rows of `appendRows`
    /// are appended, those of `replaceRows` replace the rows of the sheet
    /// (with an empty list of rows when no `replaceRows` op gave a row).
    /// `maker` makes the writer of that list.
    ///
    /// # Errors
    ///
    /// The error of finishing the writer of the rows, and the error of
    /// `SheetEdit::append_rows` or `SheetEdit::replace_rows`; the checks made
    /// when each op was applied are meant to rule out both.
    pub(in super::super) fn finish(
        mut self,
        edit: &mut SheetEdit,
        maker: &Maker<'_>,
    ) -> Result<Option<RowsWritten>, Stop> {
        let Some((op, line)) = self.first else {
            return Ok(None);
        };
        let header = (self.stream.as_mut()).map_or_else(Vec::new, Stream::take_header);
        let given = self.stream.map(Stream::finish).transpose();
        let given = given.map_err(Stop::from)?;
        let spooled = match (op, given) {
            (RowsOp::ReplaceRows, None) => Some(maker.writer().finish().map_err(Stop::from)?),
            (_, given) => given,
        };
        let rows = spooled.as_ref().and_then(SpooledRows::rows);
        let cells = spooled.as_ref().and_then(WrittenCells::of);
        match (op, spooled) {
            (RowsOp::AppendRows, Some(spooled)) => engine(edit.append_rows(spooled))?,
            (RowsOp::ReplaceRows, Some(spooled)) => engine(edit.replace_rows(spooled))?,
            (_, None) => {}
        }
        Ok(Some(RowsWritten {
            op,
            rows,
            line,
            cells,
            header,
        }))
    }
}
