//! The row heights a `SheetEdit` sets: a table by row, where a later call
//! for a row overrides the earlier ones. The `row`s of the part are not held; `rows/stream.rs`
//! applies the table to them as they are read.

mod stream;

use super::SheetEdit;
use super::cells::CellOps;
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

    /// Sets the height of `row`, as `SheetEdit::set_row_height` says.
    pub(super) fn set(&mut self, row: u32, height: Option<f64>) -> Result<(), SheetError> {
        let checked = RowHeight::new(row, height.unwrap_or(0.0))?;
        self.0.insert(row, height.map(|_| checked));
        Ok(())
    }

    /// Whether any row has a height to set.
    fn has_heights(&self) -> bool {
        self.0.values().any(Option::is_some)
    }

    /// Writes a new `sheetData` of the rows with a height or a cell to set,
    /// for a part that has none; nothing when no row has one.
    pub(super) fn write_new(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        cells: &CellOps,
    ) -> io::Result<()> {
        if !self.has_heights() && cells.is_empty() {
            return Ok(());
        }
        write!(out, "<{prefix}sheetData>")?;
        self.write_rows(out, prefix, cells, 1..END_ROW)?;
        write!(out, "</{prefix}sheetData>")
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
    /// # Errors
    ///
    /// [`SheetError::RowRange`] or [`SheetError::RowHeight`], as
    /// [`RowHeight::new`](crate::sheet::RowHeight::new) says (a `None` height is
    /// checked as 0). Nothing changes.
    pub fn set_row_height(&mut self, row: u32, height: Option<f64>) -> Result<(), SheetError> {
        self.rows.set(row, height)
    }
}
