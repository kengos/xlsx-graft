//! The row heights a `SheetEdit` sets: a table by row, where a later call
//! for a row overrides the earlier ones. The `row`s of the part are not held; `rows/stream.rs`
//! applies the table to them as they are read.

mod stream;

use super::SheetEdit;
use super::append;
use super::cells::CellOps;
use crate::SpooledRows;
use crate::error::WriteError;
use crate::sheet::{RowHeight, SheetError, write_attributes};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::ops::Range;

/// One past the last row: the end of a range of all the rows.
const END_ROW: u32 = 1_048_577;

/// The heights to set by row, `None` for a row whose height is removed.
#[derive(Debug, Default)]
pub(super) struct RowOps(BTreeMap<u32, Option<RowHeight>>);

/// The attributes of a new `row` numbered `row`, with `height` when it has
/// one.
fn row_attributes(row: u32, height: Option<&RowHeight>) -> Vec<(&'static str, String)> {
    let mut attributes = vec![("r", row.to_string())];
    attributes.extend(height.into_iter().flat_map(RowHeight::attributes));
    attributes
}

impl RowOps {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Sets the height of `row`: `height` is `None` to remove it.
    fn set(&mut self, row: u32, height: Option<RowHeight>) {
        self.0.insert(row, height);
    }

    /// The last row that has a height set or removed, 0 for none.
    pub(super) fn last_row(&self) -> u32 {
        self.0.last_key_value().map_or(0, |(row, _)| *row)
    }

    /// Whether any row has a height to set.
    pub(super) fn has_heights(&self) -> bool {
        self.0.values().any(Option::is_some)
    }

    /// Whether there is no row to write that the part lacks: no height to
    /// set, no cell to write (a range cleared writes none) and no rows
    /// appended (`appended` is whether there are).
    fn adds_nothing(&self, cells: &CellOps, appended: bool) -> bool {
        !self.has_heights() && !cells.has_cells() && !appended
    }

    /// Writes a new `sheetData` of the rows with a height or a cell to set,
    /// then the rows appended, for a part that has none; nothing when no row
    /// has one and none is appended.
    ///
    /// # Errors
    ///
    /// The error of the writer, and that of reading `appended`.
    pub(super) fn write_new(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        (cells, appended): (&CellOps, Option<&mut SpooledRows>),
    ) -> Result<(), WriteError> {
        if self.adds_nothing(cells, appended.is_some()) {
            return Ok(());
        }
        write!(out, "<{prefix}sheetData>")?;
        self.write_rows(out, prefix, cells, 1..END_ROW)?;
        if let Some(rows) = appended {
            append::write_rows(rows, out, prefix)?;
        }
        Ok(write!(out, "</{prefix}sheetData>")?)
    }

    /// Writes the rows of `rows` that the part lacks and that have a height
    /// or a cell to set, in the order of their numbers.
    fn write_rows(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        cells: &CellOps,
        rows: Range<u32>,
    ) -> io::Result<()> {
        let mut pending = BTreeMap::new();
        for (&row, height) in self.0.range(rows.clone()) {
            if let Some(height) = height {
                pending.insert(row, Some(height));
            }
        }
        for row in cells.rows(rows) {
            pending.entry(row).or_insert(None);
        }
        for (row, height) in pending {
            write!(out, "<{prefix}row")?;
            write_attributes(out, &row_attributes(row, height))?;
            if cells.has_row(row) {
                write!(out, ">")?;
                cells.write_row(out, prefix, row)?;
                write!(out, "</{prefix}row>")?;
            } else {
                out.write_all(b"/>")?;
            }
        }
        Ok(())
    }
}

impl SheetEdit {
    /// Sets the height of `row` (1 is the first), in points, or removes it
    /// (`None`: no `ht` and no `customHeight`). A later call for the row
    /// overrides the earlier ones. A row the part lacks is written when it has a height.
    ///
    /// When a height is set and the part has no `sheetViews`, `apply` adds
    /// `<sheetViews><sheetView workbookViewId="0"/></sheetViews>` (see
    /// [`FrozenPanes::write_sheet_views`](crate::sheet::FrozenPanes::write_sheet_views)
    /// for why); calls that only remove heights (`None`) add no `sheetViews`.
    ///
    /// The row counts in [`last_row`](Self::last_row), also when its height
    /// is removed.
    ///
    /// # Errors
    ///
    /// [`SheetError::RowsReplaced`] after
    /// [`replace_rows`](Self::replace_rows), before the arguments are checked;
    /// [`SheetError::RowRange`] or [`SheetError::RowHeight`], as
    /// [`RowHeight::new`](crate::sheet::RowHeight::new) says (a `None` height is
    /// checked as 0); [`SheetError::RowInAppended`] for a row of the rows
    /// [`append_rows`](Self::append_rows) took. Nothing changes.
    pub fn set_row_height(&mut self, row: u32, height: Option<f64>) -> Result<(), SheetError> {
        self.check_not_replaced()?;
        let checked = RowHeight::new(row, height.unwrap_or(0.0))?;
        self.check_row(row)?;
        self.rows.set(row, height.map(|_| checked));
        Ok(())
    }
}
