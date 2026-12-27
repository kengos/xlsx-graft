//! The writer of the rows of a sheet the session added, and of the rows
//! `appendRows` and `replaceRows` write to a sheet the workbook had: the
//! [`Maker`] that makes it when the first row or cell is given, and the
//! [`Stream`] that writes the rows to it as the ops give them. A `cell` op
//! writes its cell to the open row at once, so the stream holds the number of
//! the row, the column of its last cell and the number of the first row
//! written, and nothing else: the memory does not grow with the number of
//! rows or of cells. [`batch()`] reads the rows of a `rows`, `appendRows` or
//! `replaceRows` op and pushes them to a stream. The [`Maker`] also makes the
//! writer of the data validations of a sheet added, and gives the scratch
//! storage of the rules of a sheet the workbook had.

mod batch;

use super::spools::{SharedSpools, Spools};
use super::stop::Stop;
use xlsx_graft_cell::{DateSystem, Written};
use xlsx_graft_write::sheet::DataValidationsWriter;
use xlsx_graft_write::{Row, RowCell, RowsWriter, SpooledRows, WriteError};

pub(super) use batch::batch;
// The keys of a `rows` op outside its batch, for the tests that compare them
// with the JSON Schema of the ops.
#[cfg(test)]
pub(in crate::write) use batch::ROWS_KEYS;

/// The most bytes of the XML of a list of rules that stay in memory, before
/// they are moved to the temporary file of the lists, for a workbook written
/// to a file.
const RULE_SPILL_TO_FILE: u64 = 8 * 1024;

/// What a sheet added, or a sheet the workbook had that an op names, needs to
/// open the writer of its rows when the first row or cell is given, and to
/// hold its data validations.
pub(super) struct Maker<'s> {
    /// Where the writer deflates the rows to once they pass `spill_at`.
    spools: Spools<'s>,
    /// Where the lists of rules of every sheet of the session are moved to.
    rule_spools: SharedSpools<'s>,
    /// How many deflated bytes of rows stay in memory.
    spill_at: u64,
    /// How many bytes of the XML of a list of rules stay in memory.
    rule_spill_at: u64,
    /// The date system the workbook counts dates in.
    system: DateSystem,
}

impl<'s> Maker<'s> {
    /// A maker whose writers of rows deflate into `spools`, and whose lists of
    /// rules are moved to `rule_spools`. For a workbook written to
    /// a file the writer spills from the first byte, because a session keeps
    /// the writer of every sheet added, and of every sheet the workbook had
    /// that `appendRows` or `replaceRows` writes to, open at once and the
    /// sheets together would otherwise hold `memory_spill_at` bytes each; for
    /// a workbook written to memory the writer keeps `memory_spill_at` bytes
    /// before it spills, as the host's own scratch storage decides.
    ///
    /// A list of the data validations of a sheet keeps `memory_spill_at` bytes
    /// for a workbook written to memory, and the smaller of 8 KiB and
    /// `memory_spill_at` for one written to a file, because every sheet that
    /// has a rule keeps that much of each list until the session saves; all the
    /// lists share one temporary file, so a low limit opens no more files.
    pub(super) fn new(
        spools: Spools<'s>,
        rule_spools: SharedSpools<'s>,
        memory_spill_at: u64,
        system: DateSystem,
    ) -> Self {
        let (spill_at, rule_spill_at) = match spools {
            Spools::Files => (0, memory_spill_at.min(RULE_SPILL_TO_FILE)),
            Spools::Memory(_) => (memory_spill_at, memory_spill_at),
        };
        Self {
            spools,
            rule_spools,
            spill_at,
            rule_spill_at,
            system,
        }
    }

    /// The date system the workbook counts dates in.
    pub(super) fn system(&self) -> DateSystem {
        self.system
    }

    /// The scratch storage of the lists of rules, for the `SheetEdit` of a
    /// sheet the workbook had.
    pub(super) fn rule_spools(&self) -> SharedSpools<'s> {
        self.rule_spools.clone()
    }

    /// How many bytes of the XML of a list of rules stay in memory.
    pub(super) fn rule_spill_at(&self) -> u64 {
        self.rule_spill_at
    }

    /// A writer of data validations with no rule.
    pub(super) fn validations(&self) -> DataValidationsWriter<'s> {
        DataValidationsWriter::with_spools(Box::new(self.rule_spools()), self.rule_spill_at)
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
}

impl<'s> Stream<'s> {
    /// A stream that writes with `writer`, which has no row. `after` is the
    /// row the first row must be after: the last row of the sheet for
    /// `appendRows`, and 0 for a sheet the session added and for
    /// `replaceRows`.
    pub(super) fn new(writer: RowsWriter<'s>, after: u32) -> Self {
        Self {
            writer,
            last_row: after,
            open_column: None,
            first_row: None,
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

    /// Raises the last row given to `after`, the last row of the sheet, when
    /// `after` is greater: a `cell` or a `rowHeight` between two `appendRows`
    /// ops may have written to a row after the last row given, and a `merge`
    /// with `clearValues` between them may have a range that ends after it
    /// (it writes nothing when the range holds no value, but its last row
    /// counts). Once a row that the writer writes is pushed, `after` is never
    /// greater: the ops on a row not above the first row written are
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
