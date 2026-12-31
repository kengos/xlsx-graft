//! Tables (ECMA-376-1:2016 §18.5.1.2): the part of a table added to a sheet,
//! and the changes to the part of a table the workbook has.
//!
//! - **[`NewTable`]**: what a table added holds: its name, its range, the names
//!   of its columns, its style and whether its header shows filter buttons.
//! - **[`TableParts`]**: adds the parts of new tables to a
//!   [`PackageEdit`](crate::PackageEdit), each with the least part number and
//!   the least `id` that are free. A
//!   [`StructureEdit`](crate::structure::StructureEdit) gives it
//!   ([`table_parts`](crate::structure::StructureEdit::table_parts)).
//! - **[`TableEdit`]**: writes the part of a table the workbook has again with
//!   a [`TableChange`]: another range, its columns in another order.
//!
//! The rest of a table is in other places of the workbook: the worksheet
//! names the part in its `tableParts`
//! ([`NewWorksheet::table_parts`](crate::sheet::NewWorksheet::table_parts),
//! [`SheetEdit::add_table_parts`](crate::sheet::SheetEdit::add_table_parts)),
//! its header cells hold the names of the columns, and no other table and no
//! defined name has its name
//! ([`StructureEdit::add_table_name`](crate::structure::StructureEdit::add_table_name)).

mod existing;
mod new;
mod parts;
mod rewrite;
mod walk;

pub(crate) use existing::ExistingTable;
pub use new::NewTable;
pub(crate) use parts::TABLE_MEDIA;
pub use parts::TableParts;
pub use rewrite::{TableChange, TableEdit};

#[cfg(test)]
mod tests;
