//! The writer of the rows of a sheet the session added, and of the rows
//! `appendRows` and `replaceRows` write to a sheet the workbook had: the
//! [`Maker`] that makes it when the first row or cell is given, and the
//! [`Stream`] that writes the rows to it as the ops give them. A `cell` op
//! writes its cell to the open row at once, so the stream holds the number of
//! the row, the column of its last cell, the number of the first row written
//! and the strings of one row when it is made to ([`HeaderNames`]), and nothing
//! else: the memory does not grow with the number of rows or of cells.
//! [`batch()`] reads the rows of a `rows`, `appendRows` or `replaceRows` op and
//! pushes them to a stream.

mod batch;
mod header;

use super::spools::Spools;
use super::stop::Stop;
use xlsx_graft_cell::{DateSystem, Written};
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::{Row, RowCell, RowsWriter, SpooledRows, WriteError};

pub(super) use batch::batch;
pub(super) use header::HeaderNames;
// The keys of a `rows` op outside its batch, for the tests that compare them
// with the JSON Schema of the ops.
#[cfg(test)]
pub(in crate::write) use batch::ROWS_KEYS;

/// What a sheet added, or a sheet the workbook had that `appendRows` or
/// `replaceRows` writes to, needs to open the writer of its rows when the
/// first row or cell is given.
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
    /// the writer of every sheet added, and of every sheet the workbook had
    /// that `appendRows` or `replaceRows` writes to, open at once and the
    /// sheets together would otherwise hold `memory_spill_at` bytes each; for
    /// a workbook written to memory the writer keeps `memory_spill_at` bytes
    /// before it spills, as the host's own scratch storage decides.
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

/// The rows of a sheet added, or of the `appendRows` and `replaceRows` ops of
/// a sheet the workbook had, written as they are given.
pub(super) struct Stream<'s> {
    writer: RowsWriter<'s>,
    /// The number of the last row given: the open row's or the last pushed's,
    /// or, when it is later, the row `after` the stream was made with or the
    /// row `follow` raised it to.
    last_row: u32,
    /// The column of the last cell of the open row; `None` when no row holds
    /// a cell that `cell` ops can add to.
    open_column: Option<u16>,
    /// The number of the first row pushed that the writer writes (it has a
    /// cell or a height); `None` while no such row has been pushed.
    first_row: Option<u32>,
    /// The strings of the header row of a table, taken from the rows pushed.
    header: Option<HeaderNames>,
}

/// What a [`Stream`] is made with.
#[derive(Debug, Clone, Copy)]
pub(super) struct Start {
    /// The row the first row must be after: the last row of the sheet for
    /// `appendRows`, and 0 for a sheet the session added and for
    /// `replaceRows`.
    pub(super) after: u32,
    /// The cells of a row whose strings the stream keeps
    /// ([`Stream::header`]).
    pub(super) header: Option<CellRange>,
}

impl Start {
    /// A start after the row `after`, with no header.
    pub(super) fn after(after: u32) -> Self {
        Self {
            after,
            header: None,
        }
    }
}

impl<'s> Stream<'s> {
    /// A stream that writes with `writer`, which has no row, from `start`.
    pub(super) fn new(writer: RowsWriter<'s>, start: Start) -> Self {
        Self {
            writer,
            last_row: start.after,
            open_column: None,
            first_row: None,
            header: start.header.map(HeaderNames::of),
        }
    }

    /// The stream in `slot`, made with the writer `open` gives when the slot
    /// holds none, from `start`.
    ///
    /// # Errors
    ///
    /// The `Stop` of `open`, which leaves the slot empty.
    pub(super) fn opened<'a>(
        slot: &'a mut Option<Self>,
        start: Start,
        open: impl FnOnce() -> Result<RowsWriter<'s>, Stop>,
    ) -> Result<&'a mut Self, Stop> {
        let stream = match slot.take() {
            Some(stream) => stream,
            None => Self::new(open()?, start),
        };
        Ok(slot.insert(stream))
    }

    /// Raises the last row given to `after`, the last row of the sheet, when
    /// `after` is greater: a `cell`, an `addTable` or a `rowHeight` between two
    /// `appendRows` ops may have written to a row after the last row given, and
    /// a `merge` with `clearValues` between them may have a range that ends
    /// after it (it writes nothing when the range holds no value, but its last
    /// row counts). Once a row that the writer writes is pushed, `after` is
    /// never greater: the ops on a row not above the first row written are
    /// `row_in_appended_rows` (`SheetRows::refusal`), so `after` stays above
    /// the first row written, which is the last row given or a row above it.
    pub(super) fn follow(&mut self, after: u32) {
        self.last_row = self.last_row.max(after);
    }

    /// The number of the last row given.
    pub(super) fn last_row(&self) -> u32 {
        self.last_row
    }

    /// The number of the first row pushed that the writer writes.
    pub(super) fn first_row(&self) -> Option<u32> {
        self.first_row
    }

    /// The strings of the header the stream was made with, when a row was
    /// pushed there.
    pub(super) fn header(&self) -> Option<&HeaderNames> {
        self.header.as_ref()
    }

    /// The column of the last cell of the open row, when a row is open.
    pub(super) fn open_column(&self) -> Option<u16> {
        self.open_column
    }

    /// The columns of the strings that the last [`push`](Self::push) cut.
    pub(super) fn cut(&self) -> &[u16] {
        self.writer.last_truncated()
    }

    /// Pushes `row`, which must be after the last row given, and after the row
    /// `after` the stream was made with. The open row is closed first.
    ///
    /// # Errors
    ///
    /// `WriteError::RowOutOfOrder` for a row that is not after the last row
    /// given, and the error of `RowsWriter::push`.
    pub(super) fn push(&mut self, row: &Row<'_>) -> Result<(), WriteError> {
        self.open_column = None;
        if row.number <= self.last_row {
            let (row, last) = (row.number, self.last_row);
            return Err(WriteError::RowOutOfOrder { row, last });
        }
        self.writer.push(row)?;
        if let Some(header) = &mut self.header {
            header.take(row);
        }
        let written = !row.cells.is_empty() || row.height.is_some();
        if written && self.first_row.is_none() {
            self.first_row = Some(row.number);
        }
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
