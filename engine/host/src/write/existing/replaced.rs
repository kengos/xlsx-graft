//! [`ReplacedTable`]: the table of a worksheet the workbook had that gets the
//! rows of the `replaceRows` ops of its sheet.
//!
//! Excel repairs a table whose header cell holds anything but the name of its
//! column, so the rows are accepted for a sheet with one table, of one header
//! row, whose range can be changed, and only when they hold the names of its
//! columns in the cells of its header, in any order. The first is known when
//! the op is read, the second when the session saves, which reads the names from
//! the part of the table: the session keeps none of them. The table then has the
//! rows from the header to the last one with a cell, its columns in the order
//! of the header. Any other sheet that has a table with a header row is
//! `table_header`.

use super::rows::RowsWritten;
use crate::write::stop::Stop;
use crate::write::styles_part::Open;
use crate::write::tables::{TableRange, column_order, replaced_range};
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::{CellRange, SheetEdit, SheetTable};
use xlsx_graft_write::table::TableChange;

/// The table that gets the rows.
#[derive(Debug, Clone)]
pub(super) struct ReplacedTable {
    table: SheetTable,
    /// The cells of its header row.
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
        let header = table.header.filter(|_| table.resizable)?;
        let one = header.first().row() == header.last().row();
        one.then(|| Self {
            table: table.clone(),
            header,
            line,
        })
    }

    /// Gives the table, the only one of `edit`, the range it has with the rows
    /// `written`, so that the ranges of later calls are compared with it, and
    /// returns the range, with the place a refusal of it is reported at, and
    /// the change to the part of the table. The names of its columns are read
    /// from its part in `open`.
    ///
    /// # Errors
    ///
    /// At the first `replaceRows` op: `table_header`, with the range the table
    /// had, when the rows do not hold the names of the columns in the header;
    /// then `table_array`, with the range the table would have, when an array
    /// formula of the rows is in one of its columns. `Stop::Closed` when the
    /// part, which was read when the sheet was opened, cannot be read again.
    pub(super) fn place<R: Read + Seek>(
        &self,
        edit: &mut SheetEdit,
        written: &RowsWritten,
        open: &mut Open<'_, R>,
    ) -> Result<(TableRange, (PartName, TableChange)), Stop> {
        let last = written.cells.as_ref().map_or(0, |cells| cells.rows.1);
        let new = TableRange {
            range: replaced_range(self.header, last),
            line: self.line,
            op: "replaceRows",
            pointer: "",
        };
        let table = &self.table;
        let names = table.column_names(open.package, open.limits, open.diagnostics);
        let names = names.map_err(Stop::from)?.ok_or(Stop::Closed)?;
        let columns = column_order(&names, &written.header)
            .ok_or_else(|| new.refused(OpRefusal::TableHeader, table.table))?;
        let (first, last) = (self.header.first().column(), self.header.last().column());
        let cells = written.cells.as_ref();
        if cells.is_some_and(|cells| cells.arrays.any_in(first, last)) {
            return Err(new.refused(OpRefusal::TableArray, new.range));
        }
        edit.set_table_range(0, new.range);
        let range = new.range;
        let change = TableChange::Rows { range, columns };
        Ok((new, (table.part.clone(), change)))
    }
}
