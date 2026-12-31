//! [`TablePart`]: the [`PartWriter`] of a table part.

use super::NewTable;
use crate::sheet::{AutoFilter, write_attributes};
use crate::structure::{MAIN, flavor};
use crate::xstring::escaped;
use crate::{PartWriter, WriteError};
use std::io::Write;

const DECLARATION: &[u8] = b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// A table and what the package gives it.
pub(super) struct TablePart {
    /// Whether the workbook is Strict.
    pub(super) strict: bool,
    /// The `id` of the table.
    pub(super) id: u32,
    pub(super) table: NewTable,
}

impl PartWriter for TablePart {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        let main = MAIN.get(flavor(self.strict)).copied().unwrap_or_default();
        let table = &self.table;
        let name = escaped(&table.name);
        out.write_all(DECLARATION)?;
        write!(out, "<table xmlns=\"{main}\"")?;
        let attributes = [
            ("id", self.id.to_string()),
            ("name", name.clone()),
            ("displayName", name),
            ("ref", table.range.to_string()),
            ("totalsRowShown", "0".to_owned()),
        ];
        write_attributes(out, &attributes)?;
        out.write_all(b">")?;
        if table.filter_buttons {
            AutoFilter::new(table.range).write(out, "")?;
        }
        write!(out, "<tableColumns count=\"{}\">", table.columns.len())?;
        for (column, id) in table.columns.iter().zip(1_u32..) {
            out.write_all(b"<tableColumn")?;
            write_attributes(out, &[("id", id.to_string()), ("name", escaped(column))])?;
            out.write_all(b"/>")?;
        }
        out.write_all(b"</tableColumns>")?;
        if let Some(style) = &table.style {
            out.write_all(b"<tableStyleInfo")?;
            let attributes = [
                ("name", escaped(style)),
                ("showFirstColumn", "0".to_owned()),
                ("showLastColumn", "0".to_owned()),
                ("showRowStripes", "1".to_owned()),
                ("showColumnStripes", "0".to_owned()),
            ];
            write_attributes(out, &attributes)?;
            out.write_all(b"/>")?;
        }
        out.write_all(b"</table>")?;
        Ok(())
    }
}
