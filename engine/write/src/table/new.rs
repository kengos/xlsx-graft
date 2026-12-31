//! [`NewTable`]: the content of the part of a table added to a sheet.

use crate::sheet::{CellRange, write_attributes};
use crate::structure::{MAIN, flavor};
use crate::xstring::escaped;
use crate::{PartWriter, WriteError};
use std::io::Write;

/// A table added to a sheet, with one header row, no totals row, and no
/// formula in its columns.
///
/// Nothing here is checked: the caller gives a name
/// [`StructureEdit::add_table_name`](crate::structure::StructureEdit::add_table_name)
/// takes, a range of at least two rows, and as many columns as the range has,
/// no two with the same name, letter case aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTable {
    /// The name formulas call the table by, written as its `name` and its
    /// `displayName`.
    pub name: String,
    /// Its cells, from the header row to the last row.
    pub range: CellRange,
    /// The names of its columns, from the left. The cells of the header row
    /// hold the same texts as strings.
    pub columns: Vec<String>,
    /// The name of its style, such as `TableStyleMedium2`; `None` for a table
    /// with no style.
    pub style: Option<String>,
    /// Whether the header cells show the buttons of a filter.
    pub filter_buttons: bool,
}

/// The [`PartWriter`] of the part of `table`.
#[derive(Debug)]
pub(super) struct TableContent {
    pub(super) table: NewTable,
    /// The number of the table, which no other table of the workbook has.
    pub(super) id: u32,
    /// Whether the root is in the Strict namespace.
    pub(super) strict: bool,
}

impl PartWriter for TableContent {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        let table = &self.table;
        let main = MAIN.get(flavor(self.strict)).copied().unwrap_or_default();
        let (name, range) = (escaped(&table.name), table.range.to_string());
        out.write_all(b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<table")?;
        write_attributes(
            out,
            &[
                ("xmlns", main.to_owned()),
                ("id", self.id.to_string()),
                ("name", name.clone()),
                ("displayName", name),
                ("ref", range.clone()),
                ("totalsRowShown", "0".to_owned()),
            ],
        )?;
        out.write_all(b">")?;
        if table.filter_buttons {
            out.write_all(b"<autoFilter")?;
            write_attributes(out, &[("ref", range)])?;
            out.write_all(b"/>")?;
        }
        out.write_all(b"<tableColumns")?;
        write_attributes(out, &[("count", table.columns.len().to_string())])?;
        out.write_all(b">")?;
        for (id, column) in (1_u32..).zip(&table.columns) {
            out.write_all(b"<tableColumn")?;
            write_attributes(out, &[("id", id.to_string()), ("name", escaped(column))])?;
            out.write_all(b"/>")?;
        }
        out.write_all(b"</tableColumns>")?;
        if let Some(style) = &table.style {
            out.write_all(b"<tableStyleInfo")?;
            write_attributes(
                out,
                &[
                    ("name", style.clone()),
                    ("showFirstColumn", "0".to_owned()),
                    ("showLastColumn", "0".to_owned()),
                    ("showRowStripes", "1".to_owned()),
                    ("showColumnStripes", "0".to_owned()),
                ],
            )?;
            out.write_all(b"/>")?;
        }
        out.write_all(b"</table>")?;
        Ok(())
    }
}
