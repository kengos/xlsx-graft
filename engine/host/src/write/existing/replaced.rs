//! [`ReplacedTable`]: the table of a worksheet the workbook had that gets the
//! rows of the `replaceRows` ops of its sheet.
//!
//! Excel repairs a table whose header cell holds anything but the name of its
//! column, so the rows are accepted for a sheet with one table, of one header
//! row, whose range can be changed, and only when they hold the names of its
//! columns in the cells of its header, in any order. The first is known when
//! the op is read, the second when the session saves. The table then has the
//! rows from the header to the last one with a cell, its columns in the order
//! of the header. Any other sheet that has a table with a header row is
//! `table_header`.

use super::rows::RowsWritten;
use crate::write::stop::Stop;
use crate::write::tables::{TableRange, column_order, replaced_range};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::{CellRange, SheetEdit, SheetTable};
use xlsx_graft_write::table::TableChange;

/// The table that gets the rows, by its header row.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReplacedTable {
    /// The cells of the header row.
    pub(super) header: CellRange,
    /// The line of the first `replaceRows` op of the sheet.
    line: u64,
}

impl ReplacedTable {
    /// The table of `tables`, those of a sheet, that can get the rows of the
    /// `replaceRows` op on line `line`; `None` unless it is the only one, has
    /// one header row and its range can be changed.
    pub(super) fn of(tables: &[SheetTable], line: u64) -> Option<Self> {
        let [table] = tables else {
            return None;
        };
        let header = table.header.filter(|_| table.columns.is_some())?;
        let one = header.first().row() == header.last().row();
        one.then_some(Self { header, line })
    }

    /// Gives the table of `edit` the range it has with the rows `written`, so
    /// that the ranges of later calls are compared with it, and returns the
    /// range, with the place a refusal of it is reported at, and the change to
    /// the part of the table.
    ///
    /// # Errors
    ///
    /// At the first `replaceRows` op: `table_header`, with the range the table
    /// had, when the rows do not hold the names of the columns in the header;
    /// then `table_array`, with the range the table would have, when an array
    /// formula of the rows is in one of its columns.
    pub(super) fn place(
        &self,
        edit: &mut SheetEdit,
        written: &RowsWritten,
    ) -> Result<(TableRange, Vec<(PartName, TableChange)>), Stop> {
        let last = written.cells.as_ref().map_or(0, |cells| cells.rows.1);
        let new = TableRange {
            range: replaced_range(self.header, last),
            line: self.line,
            op: "replaceRows",
            pointer: "",
        };
        let changes: Option<Vec<(PartName, TableChange)>> = (edit.tables().iter())
            .map(|table| {
                let columns = column_order(table.columns.as_ref()?, &written.header)?;
                let range = new.range;
                Some((table.part.clone(), TableChange::Rows { range, columns }))
            })
            .collect();
        let had = edit
            .tables()
            .first()
            .map_or(self.header, |table| table.table);
        let changes = changes.ok_or_else(|| new.refused(OpRefusal::TableHeader, had))?;
        let (first, last) = (self.header.first().column(), self.header.last().column());
        let cells = written.cells.as_ref();
        if cells.is_some_and(|cells| cells.arrays.any_in(first, last)) {
            return Err(new.refused(OpRefusal::TableArray, new.range));
        }
        edit.set_table_range(0, new.range);
        Ok((new, changes))
    }
}
