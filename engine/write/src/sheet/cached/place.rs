//! [`Place`]: the row number and the column of the `row` and the `c` read
//! last, and whether the cells came in order.

use crate::sheet::edit::tag::attribute;
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::events::BytesStart;

/// The row and the column read last. A `row` with no `r` is the row after
/// the previous `row`, and a `c` with no `r` is in the column after the
/// previous `c` of its row (both attributes are optional, ECMA-376-1:2016
/// §18.3.1.73 and §18.3.1.4).
pub(super) struct Place {
    /// The number of the last `row`, 0 before the first; `None` when its `r`
    /// is not a number, or it has none and comes after such a `row`.
    row: Option<u32>,
    /// The column of the last `c` of the row, 0 before the first; `None` when
    /// the cell of that `c` is not known.
    column: Option<u16>,
    /// The last cell that was known.
    last: Option<CellRef>,
    /// Whether a cell came that is not after `last` in row order.
    disordered: bool,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            row: Some(0),
            column: Some(0),
            last: None,
            disordered: false,
        }
    }
}

impl Place {
    /// Reads `start`, the start tag of a `row`.
    pub(super) fn row(&mut self, start: &BytesStart<'_>) {
        self.row = match attribute(start, "r") {
            Some(text) => text.trim().parse().ok(),
            None => self.row.map(|row| row.saturating_add(1)),
        };
        self.column = Some(0);
    }

    /// Reads `start`, the start tag of a `c`, and returns its cell; `None`
    /// when the cell is not known: the `r` is not a cell of the row, or there
    /// is no `r` and the cell before is not known. `None` too for each cell
    /// from the first that is not after the one before in row order (a
    /// damaged part, or a second branch of an `mc:AlternateContent`), so the
    /// cells returned are in row order.
    pub(super) fn cell(&mut self, start: &BytesStart<'_>) -> Option<CellRef> {
        let at = match attribute(start, "r") {
            Some(text) => CellRef::parse(text.trim()).ok(),
            None => (self.column.zip(self.row))
                .and_then(|(column, row)| CellRef::new(column.saturating_add(1), row)),
        };
        let at = at.filter(|at| Some(at.row()) == self.row);
        self.column = at.map(CellRef::column);
        self.disordered |= at.is_some_and(|at| self.last.is_some_and(|last| at <= last));
        self.last = at.or(self.last);
        at.filter(|_| !self.disordered)
    }
}
