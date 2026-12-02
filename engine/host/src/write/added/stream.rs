//! [`Stream`]: the rows of a sheet the session added, written to a
//! [`RowsWriter`] as the ops give them. A `cell` op writes its cell to the
//! open row at once, so the stream holds the number of the row and the column
//! of its last cell and nothing else: the memory does not grow with the number
//! of rows or of cells.

use xlsx_graft_cell::Written;
use xlsx_graft_write::{Row, RowCell, RowsWriter, SpooledRows, WriteError};

/// The rows of a sheet added, written as they are given.
pub(super) struct Stream<'s> {
    writer: RowsWriter<'s>,
    /// The number of the last row given, the open row's or the last pushed's;
    /// 0 before the first.
    last_row: u32,
    /// The column of the last cell of the open row; `None` when no row holds
    /// a cell that `cell` ops can add to.
    open_column: Option<u16>,
}

impl<'s> Stream<'s> {
    /// A stream that writes with `writer`, which has no row.
    pub(super) fn new(writer: RowsWriter<'s>) -> Self {
        Self {
            writer,
            last_row: 0,
            open_column: None,
        }
    }

    /// The number of the last row given.
    pub(super) fn last_row(&self) -> u32 {
        self.last_row
    }

    /// The column of the last cell of the open row, when a row is open.
    pub(super) fn open_column(&self) -> Option<u16> {
        self.open_column
    }

    /// The columns of the strings that the last [`push`](Self::push) cut.
    pub(super) fn cut(&self) -> &[u16] {
        self.writer.last_truncated()
    }

    /// Pushes `row`, which must be after the last row given. The open row is
    /// closed first.
    ///
    /// # Errors
    ///
    /// The error of `RowsWriter::push`.
    pub(super) fn push(&mut self, row: &Row<'_>) -> Result<(), WriteError> {
        self.open_column = None;
        self.writer.push(row)?;
        self.last_row = row.number;
        Ok(())
    }

    /// Writes `cell` to the row `number`, which is opened first when it is
    /// not the open row. The caller checked that the cell is after the last
    /// one given.
    ///
    /// # Errors
    ///
    /// The error of `RowsWriter::open_row` or `RowsWriter::push_cell`.
    pub(super) fn put(&mut self, number: u32, cell: &RowCell<'_>) -> Result<Written, WriteError> {
        if self.open_column.is_none() || number != self.last_row {
            self.open_column = None;
            self.writer.open_row(number)?;
            self.last_row = number;
        }
        let written = self.writer.push_cell(cell)?;
        self.open_column = Some(cell.column);
        Ok(written)
    }

    /// Closes the open row, when there is one.
    ///
    /// # Errors
    ///
    /// The error of `RowsWriter::close_row`.
    pub(super) fn close(&mut self) -> Result<(), WriteError> {
        self.open_column = None;
        self.writer.close_row()
    }

    /// Ends the stream; the open row is closed first.
    ///
    /// # Errors
    ///
    /// The error of `RowsWriter::finish`.
    pub(super) fn finish(self) -> Result<SpooledRows, WriteError> {
        self.writer.finish()
    }
}
