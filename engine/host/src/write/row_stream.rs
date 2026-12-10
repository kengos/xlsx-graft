//! The writer of the rows of a sheet the session added: the [`Maker`] that
//! makes it when the first row or cell is given, and the [`Stream`] that
//! writes the rows to it as the ops give them. A `cell` op writes its cell to
//! the open row at once, so the stream holds the number of the row and the
//! column of its last cell and nothing else: the memory does not grow with
//! the number of rows or of cells. [`batch()`] reads the rows of a `rows` op and
//! pushes them to a stream.

mod batch;

use super::spools::Spools;
use super::stop::Stop;
use xlsx_graft_cell::{DateSystem, Written};
use xlsx_graft_write::{Row, RowCell, RowsWriter, SpooledRows, WriteError};

pub(super) use batch::batch;

/// What a sheet added needs to open the writer of its rows when the first
/// row or cell is given.
pub(super) struct Maker<'s> {
    /// Where the writer deflates the rows to once they pass `spill_at`.
    spools: Spools<'s>,
    /// How many deflated bytes of rows stay in memory.
    spill_at: u64,
    /// The date system the workbook counts dates in.
    system: DateSystem,
}

impl<'s> Maker<'s> {
    /// A maker whose writers deflate into `spools`. For a workbook written to
    /// a file the writer spills from the first byte, because a session keeps
    /// the writer of every sheet added open at once and the sheets together
    /// would otherwise hold `memory_spill_at` bytes each; for a workbook
    /// written to memory the writer keeps `memory_spill_at` bytes before it
    /// spills, as the host's own scratch storage decides.
    pub(super) fn new(spools: Spools<'s>, memory_spill_at: u64, system: DateSystem) -> Self {
        let spill_at = match spools {
            Spools::Files => 0,
            Spools::Memory(_) => memory_spill_at,
        };
        Self {
            spools,
            spill_at,
            system,
        }
    }

    /// A writer of rows with no row.
    pub(super) fn writer(&self) -> RowsWriter<'s> {
        let spools = Box::new(self.spools.clone());
        RowsWriter::with_spools(spools, self.spill_at, self.system)
    }
}

/// The rows of a sheet added, written as they are given.
pub(super) struct Stream<'s> {
    writer: RowsWriter<'s>,
    /// The number of the last row given, the open row's or the last pushed's;
    /// the `after` the stream was made with before the first.
    last_row: u32,
    /// The column of the last cell of the open row; `None` when no row holds
    /// a cell that `cell` ops can add to.
    open_column: Option<u16>,
}

impl<'s> Stream<'s> {
    /// A stream that writes with `writer`, which has no row. `after` is the
    /// last row of the sheet before the stream: 0 for a sheet the session
    /// added.
    pub(super) fn new(writer: RowsWriter<'s>, after: u32) -> Self {
        Self {
            writer,
            last_row: after,
            open_column: None,
        }
    }

    /// The stream in `slot`, made with the writer `open` gives when the slot
    /// holds none, after the row `after` (see [`new`](Self::new)).
    ///
    /// # Errors
    ///
    /// The `Stop` of `open`, which leaves the slot empty.
    pub(super) fn opened<'a>(
        slot: &'a mut Option<Self>,
        after: u32,
        open: impl FnOnce() -> Result<RowsWriter<'s>, Stop>,
    ) -> Result<&'a mut Self, Stop> {
        let stream = match slot.take() {
            Some(stream) => stream,
            None => Self::new(open()?, after),
        };
        Ok(slot.insert(stream))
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

#[cfg(test)]
mod tests;
