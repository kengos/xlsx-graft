//! The table parts (ECMA-376-1:2016 §18.5.1.2) an edit adds to a workbook, and
//! those it changes.
//!
//! A [`NewTable`] is a table to add, and [`TableParts`] adds its part to a
//! [`PackageEdit`](crate::PackageEdit) with the relationship of its
//! worksheet. An [`ExistingTable`] is what the part of a table the workbook had
//! says ([`SheetEdit::tables`](crate::sheet::SheetEdit::tables)), and a
//! [`TableEdit`] changes that part, so that the table follows the rows written
//! to its worksheet. The caller decides whether it does, and over which range.
//!
//! The caller chooses what a table to add may be before it makes one: its name with
//! [`StructureEdit::add_table_name`](crate::structure::StructureEdit::add_table_name),
//! which keeps the names of the tables and the defined names apart, and its
//! range with [`sheet::overlap_indices`](crate::sheet::overlap_indices),
//! since a table shares no cell with another table, a merged range or the
//! filter of the sheet. The header cells of the worksheet hold the names of
//! the columns, which the caller writes too: Excel repairs a workbook in
//! which one holds another value.
//!
//! - **`table/existing.rs`**: what a table part the workbook had says, and in
//!   `existing/order.rs` the order a header row puts its columns in.
//! - **`table/child.rs`**: the elements of it that an edit rewrites, and how far.
//! - **`table/edit.rs`**: the changes to it.
//! - **`table/part.rs`**: the XML of a table part added.
//! - **`table/parts.rs`**: the name of each part, the `id` of its table, and
//!   its relationship.
//! - **`table/shared.rs`**: the table parts that more than one worksheet
//!   targets.

mod child;
mod edit;
mod existing;
mod part;
mod parts;
mod shared;
#[cfg(test)]
mod tests;

use crate::sheet::CellRange;
pub use edit::{TableChange, TableEdit};
pub use existing::{ExistingTable, HeaderOrder};
pub use parts::TableParts;
pub use shared::SharedTables;
use xlsx_graft_package::Relationship;

/// The relationship types of a table part, Transitional and Strict.
const TABLE_TYPES: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/table",
];

/// Whether `relationship` is that of a worksheet to a table part.
pub(crate) fn is_table(relationship: &Relationship) -> bool {
    TABLE_TYPES.contains(&relationship.rel_type())
}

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
