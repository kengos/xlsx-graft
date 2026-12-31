//! The table parts (ECMA-376-1:2016 §18.5.1.2) an edit adds to a workbook: a
//! [`NewTable`] is what a table is, and [`TableParts`] adds its part to a
//! [`PackageEdit`](crate::PackageEdit) with the relationship of its
//! worksheet.
//!
//! The caller chooses what a table may be before it makes one: its name with
//! [`StructureEdit::add_table_name`](crate::structure::StructureEdit::add_table_name),
//! which keeps the names of the tables and the defined names apart, and its
//! range with [`sheet::overlap_indices`](crate::sheet::overlap_indices),
//! since a table shares no cell with another table, a merged range or the
//! filter of the sheet. The header cells of the worksheet hold the names of
//! the columns, which the caller writes too: Excel repairs a workbook in
//! which one holds another value.
//!
//! - **`table/existing.rs`**: what a table part the workbook had says.
//! - **`table/part.rs`**: the XML of a table part added.
//! - **`table/parts.rs`**: the name of each part, the `id` of its table, and
//!   its relationship.

mod existing;
mod part;
mod parts;
#[cfg(test)]
mod tests;

use crate::sheet::CellRange;
pub(crate) use existing::ExistingTable;
pub use parts::TableParts;

/// A table to add to a worksheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTable {
    /// Its `name` and `displayName`, one that
    /// [`StructureEdit::add_table_name`](crate::structure::StructureEdit::add_table_name)
    /// took.
    pub name: String,
    /// Its `ref`: one header row, then at least one row.
    pub range: CellRange,
    /// The names of its columns, one for each column of `range`: each 1 to
    /// 255 UTF-16 code units with no control character, and no two the same,
    /// letter case aside.
    pub columns: Vec<String>,
    /// The `name` of its `tableStyleInfo`, which stripes the rows; `None`
    /// writes no `tableStyleInfo`.
    pub style: Option<String>,
    /// Whether its header cells have filter buttons (`autoFilter`).
    pub filter_buttons: bool,
}
