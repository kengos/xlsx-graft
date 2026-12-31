//! [`HeaderRow`]: the texts of one row of the rows of a `replaceRows` op, the row
//! of the header cells of the table of its sheet, kept as the rows go by: reading
//! the rows again once they are written would take as long as they are many. The
//! row is in one line of the ops, so what is kept is bounded by that of a line.

use xlsx_graft_cell::CellValue;
use xlsx_graft_write::Row;
use xlsx_graft_write::sheet::CellRange;

/// The texts of the cells of a range of one row.
pub(in crate::write) struct HeaderRow {
    /// The cells of the row that are kept.
    range: CellRange,
    /// The text of each cell from the left, `None` for a cell that is not a
    /// string; empty while the row has not been given.
    texts: Vec<Option<String>>,
}

impl HeaderRow {
    /// Keeps the texts of the cells of `range` in its first row.
    pub(in crate::write) fn new(range: CellRange) -> Self {
        Self {
            range,
            texts: Vec::new(),
        }
    }

    /// Keeps the texts of `row` when it is the row to keep.
    pub(super) fn see(&mut self, row: &Row<'_>) {
        if row.number != self.range.first().row() {
            return;
        }
        let first = self.range.first().column();
        let columns = first..=self.range.last().column();
        self.texts = columns.clone().map(|_| None).collect();
        for cell in row.cells {
            let place = cell.column.checked_sub(first).map(usize::from);
            let text = place.and_then(|place| self.texts.get_mut(place));
            if let (Some(text), CellValue::String(string)) = (text, &cell.value) {
                *text = Some((*string).to_owned());
            }
        }
    }

    /// The texts kept; empty when the row was not given.
    pub(in crate::write) fn into_texts(self) -> Vec<Option<String>> {
        self.texts
    }
}
