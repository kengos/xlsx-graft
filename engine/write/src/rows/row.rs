//! [`Row`] and [`RowCell`]: what a [`RowsWriter`](crate::RowsWriter) takes
//! for one row and for each cell in it.

use xlsx_graft_cell::CellValue;

/// A row to write: the row number, its cells in ascending column order, and
/// its height. Made with [`Row::new`], which gives the row no height; the
/// height is set by assigning the field.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Row<'a> {
    /// The row number, from 1 to 1,048,576.
    pub number: u32,
    /// The cells of the row, each in a column after the column of the cell before it.
    pub cells: &'a [RowCell<'a>],
    /// The height of the row in points, from 0 to 409 (the greatest row
    /// height Excel accepts: Excel specifications and limits), or `None` for a
    /// row with no height of its own. A height is written as `ht` with
    /// `customHeight="1"`, as [`RowHeight`](crate::sheet::RowHeight) does.
    pub height: Option<f64>,
}

impl<'a> Row<'a> {
    /// The row `number` holding `cells`, with no height.
    #[must_use]
    pub fn new(number: u32, cells: &'a [RowCell<'a>]) -> Self {
        Self {
            number,
            cells,
            height: None,
        }
    }
}

/// A cell of a [`Row`]: what [`write_cell`](xlsx_graft_cell::write_cell) takes besides the row. Made with
/// [`RowCell::new`].
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct RowCell<'a> {
    /// The column, from 1 (A) to 16,384 (XFD).
    pub column: u16,
    /// The index into `cellXfs` of the cell's format; `None` and `Some(0)` write no
    /// `s` attribute.
    pub style: Option<u32>,
    /// What the cell holds.
    pub value: CellValue<'a>,
}

impl<'a> RowCell<'a> {
    /// The cell in `column` with the cell format `style` and the value
    /// `value`.
    #[must_use]
    pub fn new(column: u16, style: Option<u32>, value: CellValue<'a>) -> Self {
        Self {
            column,
            style,
            value,
        }
    }
}
