//! A row written one cell at a time: `open_row`, `push_cell` and `close_row`
//! of [`RowsWriter`], which write each cell to the deflate stream as it is
//! given, so the caller holds no cell of the row.

use super::{Extent, RowCell, RowsWriter};
use crate::error::WriteError;
use std::io::Write;
use xlsx_graft_cell::{CellRef, Written, write_cell};

/// The row that `open_row` opened and `close_row` has not closed.
#[derive(Debug, Clone, Copy)]
pub(super) struct OpenRow {
    number: u32,
    /// The column of the last cell written, 0 before the first.
    last_column: u16,
}

impl RowsWriter<'_> {
    /// Opens the row `number`, so that [`push_cell`](Self::push_cell) writes
    /// its cells. The row that is open, if any, is closed first, whether or
    /// not this call is refused. A row with no height is written: a row opened
    /// with `open_row` has none.
    ///
    /// The row number is checked as [`push`](Self::push) checks it: it is in 1
    /// to 1,048,576, then after the last row opened or pushed (a row with no
    /// cell included). Nothing of the row is written until its first cell is.
    /// A row that is closed with no cell writes nothing and still counts for
    /// the order.
    ///
    /// # Errors
    ///
    /// [`WriteError::RowOutOfRange`] and [`WriteError::RowOutOfOrder`] are
    /// the caller's mistakes: no row is open afterwards. [`WriteError::Spool`]
    /// when closing the open row fails on the scratch storage, and
    /// [`WriteError::Unusable`] after such a failure.
    pub fn open_row(&mut self, number: u32) -> Result<(), WriteError> {
        self.cut.clear();
        self.close_row()?;
        self.check_row(number)?;
        self.open = Some(OpenRow {
            number,
            last_column: 0,
        });
        Ok(())
    }

    /// Writes `cell` to the row that is open, and says whether its string was
    /// cut to 32,767 UTF-16 code units (`Written::Truncated`; see
    /// [`SpooledRows::truncated`](crate::SpooledRows::truncated)). The first
    /// cell written to the row starts the `<row>` element. The cell is checked
    /// in this order: its column is in 1 to 16,384, then after the column of
    /// the cell before it in the row, then
    /// [`write_cell`] accepts its value. [`last_truncated`](Self::last_truncated)
    /// holds the column of the cell when its string was cut, and is empty
    /// otherwise.
    ///
    /// # Errors
    ///
    /// [`WriteError::NoOpenRow`], [`WriteError::ColumnOutOfRange`],
    /// [`WriteError::CellOutOfOrder`] and [`WriteError::CellRefused`] are the
    /// caller's mistakes: the cell was not written, the row stays open and the
    /// writer is as it was before the call. [`WriteError::Spool`] when the
    /// scratch storage fails; after it every later call returns
    /// [`WriteError::Unusable`].
    pub fn push_cell(&mut self, cell: &RowCell<'_>) -> Result<Written, WriteError> {
        self.cut.clear();
        if self.failed {
            return Err(WriteError::Unusable);
        }
        let open = self.open.ok_or(WriteError::NoOpenRow)?;
        let row = open.number;
        let at = CellRef::new(cell.column, row).ok_or(WriteError::ColumnOutOfRange {
            row,
            column: cell.column,
        })?;
        if cell.column <= open.last_column {
            return Err(WriteError::CellOutOfOrder {
                row,
                column: cell.column,
                last: open.last_column,
            });
        }
        self.buffer.clear();
        if open.last_column == 0 {
            write!(self.buffer, r#"<row r="{row}">"#)?;
        }
        let value = (cell.style, &cell.value);
        let written = write_cell(&mut self.buffer, at, value.0, value.1, self.system)
            .map_err(|source| WriteError::CellRefused { at, source })?;
        self.write_buffer()?;
        self.open = Some(OpenRow {
            last_column: cell.column,
            ..open
        });
        let first_written = self.written.map_or(row, |(first, _)| first);
        self.written = Some((first_written, row));
        self.extent = Some(Extent::with_row(self.extent, row, cell.column, cell.column));
        self.columns.add(cell);
        if written == Written::Truncated {
            self.truncated = self.truncated.saturating_add(1);
            self.cut.push(cell.column);
        }
        Ok(written)
    }

    /// Closes the row that is open, writing the end of its `<row>` element
    /// when a cell was written to it. Nothing happens when no row is open.
    /// [`push`](Self::push), [`open_row`](Self::open_row) and
    /// [`finish`](Self::finish) close the open row themselves.
    ///
    /// # Errors
    ///
    /// [`WriteError::Spool`] when the scratch storage fails, and
    /// [`WriteError::Unusable`] after such a failure.
    pub fn close_row(&mut self) -> Result<(), WriteError> {
        if self.failed {
            return Err(WriteError::Unusable);
        }
        let Some(open) = self.open.take() else {
            return Ok(());
        };
        if open.last_column != 0 {
            self.buffer.clear();
            self.buffer.extend_from_slice(b"</row>");
            self.write_buffer()?;
        }
        self.last_row = Some(open.number);
        Ok(())
    }
}
