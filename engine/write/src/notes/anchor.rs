//! [`Frames`]: where the frame of a note is drawn, a frame of 128 by 74 pixels
//! to the right of its cell, or to the left where the sheet ends.

use crate::sheet::ColumnSpans;
use xlsx_graft_cell::CellRef;

/// How wide a frame is, in pixels, when the sheet is wide enough.
const WIDTH: u32 = 128;
/// How high a frame is.
const HEIGHT: u32 = 74;
/// The pixels between a frame and the column of its cell.
const GAP: u32 = 15;
/// The pixels of a row. The heights the sheet gives are not looked at.
const ROW: u32 = 20;
/// The last row a frame starts in, from 0: it ends in the last one of the sheet.
const LAST_TOP: u32 = 1_048_571;

/// Columns of one width.
#[derive(Debug)]
struct Run {
    /// The first column, from 0.
    first: u32,
    /// The pixels of each.
    pixels: u32,
    /// The pixels of the columns to the left.
    start: u32,
}

/// The columns of a sheet, to place the frames of its notes on.
#[derive(Debug)]
pub(super) struct Frames {
    /// The columns from A on, the first one starting at column and pixel 0.
    runs: Vec<Run>,
    /// The pixels of all the columns.
    width: u32,
}

impl Frames {
    /// The frames of a sheet whose columns are as wide as `columns` says.
    pub(super) fn new(columns: &ColumnSpans) -> Self {
        let (mut runs, mut width) = (Vec::new(), 0);
        for span in columns.iter() {
            runs.push(Run {
                first: u32::from(span.first) - 1,
                pixels: span.pixels,
                start: width,
            });
            width += (u32::from(span.last) + 1 - u32::from(span.first)) * span.pixels;
        }
        Self { runs, width }
    }

    /// The pixels to the left of the column `column`, from 0; one past the last
    /// column gives the pixels of all.
    fn left_of(&self, column: u32) -> u32 {
        let after = self.runs.partition_point(|run| run.first <= column);
        let run = after.checked_sub(1).and_then(|index| self.runs.get(index));
        run.map_or(0, |run| run.start + (column - run.first) * run.pixels)
    }

    /// The column, from 0, that the pixel `pixel` of the sheet is in, and the
    /// pixels to the left of it in that column.
    fn column_at(&self, pixel: u32) -> (u32, u32) {
        // The last run that starts there or before: one of no width starts where
        // the next one does.
        let after = self.runs.partition_point(|run| run.start <= pixel);
        let run = after.checked_sub(1).and_then(|index| self.runs.get(index));
        let within = run.and_then(|run| {
            let pixels = pixel - run.start;
            let columns = pixels.checked_div(run.pixels)?;
            Some((run.first + columns, pixels - columns * run.pixels))
        });
        within.unwrap_or((0, 0))
    }

    /// The pixels where the frame of a cell in `column`, from 0, starts and ends.
    fn sides(&self, column: u32) -> (u32, u32) {
        let last = self.width.saturating_sub(1);
        let width = WIDTH.min(last);
        let right = self.left_of(column + 1) + GAP;
        let left = if right + width > last {
            self.left_of(column).saturating_sub(GAP + width)
        } else {
            right
        };
        (left, left + width)
    }

    /// The `x:Anchor` of the note of `cell` (ECMA-376-4:2016 §19.4.2.3): the
    /// column and the pixels in it of the left side, the row and the pixels in it
    /// of the top, then those of the right side and the bottom, all from 0.
    pub(super) fn anchor(&self, cell: CellRef) -> [u32; 8] {
        let (left, right) = self.sides(u32::from(cell.column()) - 1);
        let (left, right) = (self.column_at(left), self.column_at(right));
        let (top, above) = match cell.row().checked_sub(2) {
            Some(row) => (row.min(LAST_TOP), 10),
            None => (0, 2),
        };
        let below = above + HEIGHT;
        let bottom = (top + below / ROW, below % ROW);
        [
            left.0, left.1, top, above, right.0, right.1, bottom.0, bottom.1,
        ]
    }
}

#[cfg(test)]
mod tests;
