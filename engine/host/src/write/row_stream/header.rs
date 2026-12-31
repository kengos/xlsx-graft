//! [`HeaderNames`]: the strings that the rows pushed to a `Stream` have in the
//! cells of the header row of a table, kept from the one row that has them.

use xlsx_graft_cell::CellValue;
use xlsx_graft_write::Row;
use xlsx_graft_write::sheet::CellRange;

/// The strings of the cells of one row, those of a header row of a table.
#[derive(Debug, Clone)]
pub(in crate::write) struct HeaderNames {
    /// The cells of the row.
    cells: CellRange,
    /// What each cell holds, from the left: `None` for one that holds anything
    /// but a string. Empty until the row is given.
    names: Vec<Option<String>>,
}

impl HeaderNames {
    /// No string yet of the first row of `cells`.
    pub(super) fn of(cells: CellRange) -> Self {
        Self {
            cells,
            names: Vec::new(),
        }
    }

    /// Keeps the strings of `row` when it is the row of the cells.
    pub(super) fn take(&mut self, row: &Row<'_>) {
        let (first, last) = (self.cells.first(), self.cells.last());
        if row.number != first.row() {
            return;
        }
        let columns = first.column()..=last.column();
        self.names = vec![None; columns.len()];
        for cell in row.cells {
            let index = cell.column.checked_sub(first.column()).map(usize::from);
            if let CellValue::String(text) = cell.value
                && let Some(name) = index.and_then(|index| self.names.get_mut(index))
            {
                *name = Some(text.to_owned());
            }
        }
    }

    /// What each cell holds, from the left, as `None` for one that holds
    /// anything but a string; empty when no row was given for the cells.
    pub(in crate::write) fn names(&self) -> &[Option<String>] {
        &self.names
    }
}

#[cfg(test)]
mod tests;
