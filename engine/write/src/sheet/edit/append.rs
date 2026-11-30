//! The rows a `SheetEdit` appends at the end of `sheetData`
//! (`SheetEdit::append_rows`), the row they must start after
//! (`SheetEdit::last_row`) and the check that no later call touches them.
//! `rows/stream.rs` writes them, in the same stream as the heights and the
//! cells.

mod stream;

use super::SheetEdit;
use crate::SpooledRows;
use crate::sheet::{CellRange, SheetError};

pub(super) use stream::write as write_rows;

/// The rows appended, held as `RowsWriter::finish` returned them (deflated, in
/// memory or in a spool).
#[derive(Debug)]
pub(super) struct Appended {
    pub(super) rows: SpooledRows,
    /// The first row written (a row with a cell or a height); `None` when no
    /// row is written, in which case nothing is written and no row is refused.
    first: Option<u32>,
}

impl Appended {
    /// Whether there is a row to write.
    fn writes(&self) -> bool {
        self.first.is_some()
    }

    /// The rows to write, `None` when the append has no row to write.
    pub(super) fn pending(appended: &mut Option<Self>) -> Option<&mut SpooledRows> {
        let appended = appended.as_mut().filter(|appended| appended.writes());
        appended.map(|appended| &mut appended.rows)
    }
}

impl SheetEdit {
    /// Appends `rows` (what `RowsWriter::finish` returned) after the last
    /// row of the sheet: `apply` writes them at the end of `sheetData`, in
    /// the one stream that writes the heights and the cells, so the rows a
    /// `RowsWriter` made are written after the part's rows, with neither the
    /// part's rows nor the appended rows inflated in memory as a whole. A part
    /// with an empty `sheetData`, or none, gets the rows in a `sheetData` of
    /// its own. When the part has a `dimension` its `ref` is widened to hold
    /// the cells of `rows` ([`SpooledRows::cells`]), and a part with none gets
    /// none. The `rows`
    /// are written as they were made: a shared string index in one of them
    /// is not checked against the part `sharedStrings`, which is not read.
    ///
    /// When a row of `rows` has a height (`Row::height`) and the part has no
    /// `sheetViews`, `apply` adds
    /// `<sheetViews><sheetView workbookViewId="0"/></sheetViews>` (see
    /// [`FrozenPanes::write_sheet_views`](crate::sheet::FrozenPanes::write_sheet_views)
    /// for why).
    ///
    /// `rows` are taken once: a `SheetEdit` appends one `SpooledRows`, and
    /// the rows of a second call are refused, also when the first wrote no
    /// row. `rows` with neither a cell nor a height write nothing and leave
    /// `dimension` as it is; a row with a height and no cell is written as an
    /// empty `row` and does not widen `dimension`. A
    /// call that is refused changes nothing: `rows` is dropped, and a caller
    /// that wants to append again makes the rows again.
    ///
    /// The first row of `rows` that is written (it has a cell or a height)
    /// must be after [`last_row`](Self::last_row). After the append, a call
    /// that touches the first row written of `rows` or a row after it is refused
    /// ([`SheetError::RowInAppended`]): the appended rows are not changed.
    ///
    /// # Errors
    ///
    /// [`SheetError::RowsAppended`] for a second call;
    /// [`SheetError::AppendOverlap`] when the first row of `rows` that is
    /// written is not after [`last_row`](Self::last_row);
    /// [`SheetError::RowsReplaced`] after
    /// [`replace_rows`](Self::replace_rows). Nothing changes.
    pub fn append_rows(&mut self, rows: SpooledRows) -> Result<(), SheetError> {
        self.check_not_replaced()?;
        if self.appended.is_some() {
            return Err(SheetError::RowsAppended);
        }
        let first = rows.written_rows().map(|(first, _)| first);
        let last = self.last_row();
        if let Some(first) = first.filter(|&first| first <= last) {
            return Err(SheetError::AppendOverlap { first, last });
        }
        self.appended = Some(Appended { rows, first });
        Ok(())
    }

    /// The last row the sheet has or the calls of this `SheetEdit` touched,
    /// 0 for none: the greatest of the last `row` of the part (the greatest
    /// `r` of its rows; a row with no `r` follows the row before it), the last
    /// row of a [`set_cell`](Self::set_cell) or
    /// [`set_cell_style`](Self::set_cell_style), of a
    /// [`set_row_height`](Self::set_row_height) (also with `None`, which
    /// removes the height), of a range of
    /// [`clear_merged_values`](Self::clear_merged_values) (the range's last
    /// row, whether or not the part has cells there), and the last row written
    /// of the rows appended (a row with only a height included).
    /// [`append_rows`](Self::append_rows) takes the rows that start after it.
    ///
    /// After [`replace_rows`](Self::replace_rows) it is the last row written
    /// of the rows that replaced the rows of the part, 0 when none was
    /// written: the rows of the part are not in the sheet any more, and no
    /// call that adds a row is accepted any more.
    ///
    /// `open` counts the rows of the part as it reads them, holding no more
    /// than the greatest row number.
    #[must_use]
    pub fn last_row(&self) -> u32 {
        if let Some(replaced) = &self.replaced {
            return replaced.written_rows().map_or(0, |(_, last)| last);
        }
        let appended = self
            .appended
            .as_ref()
            .and_then(|appended| appended.rows.written_rows());
        let appended = appended.map_or(0, |(_, last)| last);
        (self.part_last_row)
            .max(self.rows.last_row())
            .max(self.cells.last_row())
            .max(appended)
    }

    /// Refuses a call that touches the row `row` when it is in the rows
    /// appended.
    ///
    /// # Errors
    ///
    /// [`SheetError::RowInAppended`].
    pub(super) fn check_row(&self, row: u32) -> Result<(), SheetError> {
        match self.appended.as_ref().and_then(|appended| appended.first) {
            Some(first) if row >= first => Err(SheetError::RowInAppended { row, first }),
            _ => Ok(()),
        }
    }

    /// Whether rows to write (with a cell or a height) were appended.
    pub(super) fn has_appended(&self) -> bool {
        self.appended.as_ref().is_some_and(Appended::writes)
    }

    /// The smallest range that holds the cells written and the appended
    /// cells, `None` when there is none.
    pub(super) fn bounds(&self) -> Option<CellRange> {
        let appended = self
            .appended
            .as_ref()
            .and_then(|appended| appended.rows.cells());
        let appended = appended.map(|(first, last)| CellRange::new(first, last));
        match (self.cells.bounds(), appended) {
            (Some(written), Some(appended)) => Some(written.union(appended)),
            (written, appended) => written.or(appended),
        }
    }
}
