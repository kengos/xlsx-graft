//! [`RowsWriter`]: the rows of a worksheet's `<sheetData>`, written one at a
//! time and held deflated until the worksheet part is written.

mod buffer;
mod cells;
mod columns;
mod extent;
mod row;
mod spooled;
#[cfg(test)]
mod tests;

use crate::deflate::DeflateWriter;
use crate::error::WriteError;
use crate::sheet::RowHeight;
use cells::OpenRow;
use columns::WrittenColumns;
use extent::Extent;
use std::io::Write;
use xlsx_graft_cell::{CellRef, DateSystem, Written, number_text, write_cell};
use xlsx_graft_spool::SpoolFactory;

pub use columns::ColumnSet;
pub use row::{Row, RowCell};
pub use spooled::SpooledRows;

/// The first and last column (`None` for a row with no cell) and the count
/// of cut strings of the row `build` wrote into `buffer`.
struct Built {
    columns: Option<(u16, u16)>,
    truncated: u64,
}

/// Writes the rows of a worksheet's `<sheetData>`: each [`push`](Self::push)
/// is a `<row>` element with its cells, deflated when it is pushed, so a worksheet
/// does not have to be held whole in memory. [`finish`](Self::finish) returns
/// the rows as [`SpooledRows`].
///
/// A row can also be written one cell at a time: [`open_row`](Self::open_row),
/// then [`push_cell`](Self::push_cell) for each cell, then
/// [`close_row`](Self::close_row). Each cell is deflated when it is pushed, so
/// the caller holds no cell of the row.
///
/// Rows come in ascending row order, and the cells of a row in ascending
/// column order. Only the `<row>` elements are written: the `<sheetData>`
/// tags, the `<dimension>` and the rest of the worksheet are written by the caller.
/// A row with a height and no cell is written as an empty `<row>`; a row with
/// neither is not written.
///
/// ```
/// use xlsx_graft_cell::{CellValue, DateSystem};
/// use xlsx_graft_spool::MemorySpools;
/// use xlsx_graft_write::{Row, RowCell, RowsWriter};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut spools = MemorySpools;
/// let mut writer = RowsWriter::new(&mut spools, 1 << 20, DateSystem::Base1900);
/// let cells = [RowCell::new(2, None, CellValue::Integer(7))];
/// writer.push(&Row::new(3, &cells))?;
/// let mut rows = writer.finish()?;
/// let mut xml = Vec::new();
/// rows.write_sheet_data(&mut xml)?;
/// assert_eq!(xml, br#"<row r="3"><c r="B3"><v>7</v></c></row>"#);
/// # Ok(())
/// # }
/// ```
pub struct RowsWriter<'a> {
    deflate: DeflateWriter<'a>,
    system: DateSystem,
    /// The bytes of the row being built, cleared and reused for the next row pushed.
    buffer: Vec<u8>,
    /// The row number of the last row pushed, a row without cells included;
    /// `None` before the first push.
    last_row: Option<u32>,
    /// The row that [`open_row`](Self::open_row) opened and that has not been
    /// closed.
    open: Option<OpenRow>,
    /// The first and last row written, a row with only a height included;
    /// `None` before the first row written.
    written: Option<(u32, u32)>,
    extent: Option<Extent>,
    columns: WrittenColumns,
    truncated: u64,
    /// The columns of the strings cut in the row of the last push, in
    /// ascending order; emptied at the start of each push.
    cut: Vec<u16>,
    /// Whether one of the rows written to the deflate stream has a height
    /// (`Row::height` is `Some`).
    heights: bool,
    /// Whether writing a row to the deflate stream failed: the rows stored
    /// are then incomplete.
    failed: bool,
}

impl<'a> RowsWriter<'a> {
    /// A writer with no row, which deflates the rows into memory until the
    /// deflated bytes would pass `spill_at` and into a spool of `spools`
    /// after that. `system` is the date system the workbook counts dates in.
    pub fn new(spools: &'a mut dyn SpoolFactory, spill_at: u64, system: DateSystem) -> Self {
        Self::from_deflate(DeflateWriter::new(spools, spill_at), system)
    }

    /// As [`new`](Self::new), but the writer owns `spools`, so it holds no
    /// borrow: a caller that keeps several writers open at once gives each
    /// its own factory (or a handle to a shared one).
    pub fn with_spools(
        spools: Box<dyn SpoolFactory + 'a>,
        spill_at: u64,
        system: DateSystem,
    ) -> Self {
        Self::from_deflate(DeflateWriter::with_spools(spools, spill_at), system)
    }

    fn from_deflate(deflate: DeflateWriter<'a>, system: DateSystem) -> Self {
        Self {
            deflate,
            system,
            buffer: Vec::new(),
            last_row: None,
            open: None,
            written: None,
            extent: None,
            columns: WrittenColumns::default(),
            truncated: 0,
            cut: Vec::new(),
            heights: false,
            failed: false,
        }
    }

    /// The columns of the strings that the last [`push`](Self::push),
    /// [`push_cell`](Self::push_cell) or [`open_row`](Self::open_row) cut to
    /// 32,767 UTF-16 code units (see [`SpooledRows::truncated`]), in
    /// ascending order. `open_row` cuts nothing, so it leaves the list empty.
    /// Empty before the first call, after a call that cut nothing, and after
    /// a call that returned an error. It holds the cut cells of one row at
    /// most: the next of these calls empties it, and
    /// [`close_row`](Self::close_row) and [`finish`](Self::finish) leave it as
    /// it is.
    #[must_use]
    pub fn last_truncated(&self) -> &[u16] {
        &self.cut
    }

    /// Writes `row`, after closing the row that is open (see
    /// [`close_row`](Self::close_row)), whether or not this call is refused.
    /// A row without cells and without a height writes
    /// nothing, and the next push must give a row number after the row number
    /// of the row without cells. A row with a height and no cell is written
    /// as `<row r="N" ht="…" customHeight="1"/>`.
    ///
    /// The row is checked and built whole before anything is written, in
    /// this order: the row number is in 1 to 1,048,576, then after the last
    /// row pushed; then the height, when there is one, is finite and in 0 to
    /// 409; then for each cell in order, its column is in 1 to 16,384,
    /// then after the column of the cell before it, then
    /// [`write_cell`] accepts its value. The error returned is the one of the first check that fails.
    ///
    /// # Errors
    ///
    /// [`WriteError::RowOutOfRange`], [`WriteError::RowOutOfOrder`],
    /// [`WriteError::RowHeightOutOfRange`],
    /// [`WriteError::ColumnOutOfRange`], [`WriteError::CellOutOfOrder`] and
    /// [`WriteError::CellRefused`] are the caller's mistakes: nothing was
    /// written and the writer is as it was before the call.
    /// [`WriteError::Spool`] when the scratch storage fails. After a `Spool` error,
    /// every later `push` and [`finish`](Self::finish) return
    /// [`WriteError::Unusable`].
    pub fn push(&mut self, row: &Row<'_>) -> Result<(), WriteError> {
        self.cut.clear();
        self.close_row()?;
        self.check_row(row.number)?;
        if let Some(height) = row.height.filter(|height| !valid_height(*height)) {
            return Err(WriteError::RowHeightOutOfRange {
                row: row.number,
                height,
            });
        }
        let built = self.build(row).inspect_err(|_| self.cut.clear())?;
        let Some(built) = built else {
            self.last_row = Some(row.number);
            return Ok(());
        };
        self.write_buffer().inspect_err(|_| self.cut.clear())?;
        self.last_row = Some(row.number);
        let first_written = self.written.map_or(row.number, |(first, _)| first);
        self.written = Some((first_written, row.number));
        if let Some((first, last)) = built.columns {
            self.extent = Some(Extent::with_row(self.extent, row.number, first, last));
        }
        row.cells.iter().for_each(|cell| self.columns.add(cell));
        self.truncated = self.truncated.saturating_add(built.truncated);
        self.heights |= row.height.is_some();
        Ok(())
    }

    /// Closes the row that is open, ends the deflate stream and returns the
    /// rows written.
    ///
    /// # Errors
    ///
    /// [`WriteError::Spool`] when the scratch storage cannot be made or
    /// written; [`WriteError::Unusable`] when an earlier push failed on the
    /// scratch storage.
    pub fn finish(mut self) -> Result<SpooledRows, WriteError> {
        self.close_row()?;
        let deflated = self.deflate.finish()?;
        Ok(SpooledRows {
            buffer: deflated.buffer,
            written: self.written,
            extent: self.extent,
            columns: self.columns,
            truncated: self.truncated,
            heights: self.heights,
        })
    }

    /// Checks the row number `number` for [`push`](Self::push) and
    /// [`open_row`](Self::open_row): it is in 1 to 1,048,576, then after the
    /// last row pushed or opened.
    fn check_row(&self, number: u32) -> Result<(), WriteError> {
        if !(1..=CellRef::MAX_ROW).contains(&number) {
            return Err(WriteError::RowOutOfRange { row: number });
        }
        let last = self.last_row.unwrap_or(0);
        if number <= last {
            return Err(WriteError::RowOutOfOrder { row: number, last });
        }
        Ok(())
    }

    /// Builds `row` as `<row r="N" ht="H" customHeight="1">…</row>` in `buffer`
    /// (`<row r="N" ht="H" customHeight="1"/>` for a row with no cell; no `ht`
    /// and no `customHeight` for a row with no height); `None`, with nothing
    /// written to `buffer`, when the row has no cell and no height.
    fn build(&mut self, row: &Row<'_>) -> Result<Option<Built>, WriteError> {
        let (first, last) = (row.cells.first(), row.cells.last());
        if first.is_none() && row.height.is_none() {
            return Ok(None);
        }
        self.buffer.clear();
        write!(self.buffer, r#"<row r="{}""#, row.number)?;
        if let Some(height) = row.height {
            // The height was checked to be finite, so `number_text` returns `Ok`.
            let text = number_text(height).unwrap_or_default();
            write!(self.buffer, r#" ht="{text}" customHeight="1""#)?;
        }
        let Some((first, last)) = first.zip(last) else {
            self.buffer.extend_from_slice(b"/>");
            return Ok(Some(Built {
                columns: None,
                truncated: 0,
            }));
        };
        self.buffer.push(b'>');
        let mut previous = 0_u16;
        let mut truncated = 0_u64;
        for cell in row.cells {
            let at = CellRef::new(cell.column, row.number).ok_or(WriteError::ColumnOutOfRange {
                row: row.number,
                column: cell.column,
            })?;
            if cell.column <= previous {
                return Err(WriteError::CellOutOfOrder {
                    row: row.number,
                    column: cell.column,
                    last: previous,
                });
            }
            previous = cell.column;
            let written = write_cell(&mut self.buffer, at, cell.style, &cell.value, self.system)
                .map_err(|source| WriteError::CellRefused { at, source })?;
            if written == Written::Truncated {
                truncated += 1;
                self.cut.push(cell.column);
            }
        }
        self.buffer.extend_from_slice(b"</row>");
        Ok(Some(Built {
            columns: Some((first.column, last.column)),
            truncated,
        }))
    }
}

/// Whether `height` is a height a row can have: finite, from 0 to 409.
fn valid_height(height: f64) -> bool {
    (0.0..=RowHeight::MAX_HEIGHT).contains(&height)
}
