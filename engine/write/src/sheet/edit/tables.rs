//! [`SheetTable`]: the `ref` of each table of a sheet, and its header rows
//! when it has them, read from each table part the sheet's Relationships part
//! targets (`table/existing.rs`). `merge` refuses a
//! range that overlaps a `ref`, and the caller refuses to write a value to the
//! header cells.

use crate::error::WriteError;
use crate::sheet::CellRange;
use crate::table::ExistingTable;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, Location};
use xlsx_graft_package::{Package, Target};
use xlsx_graft_xml::XmlLimits;

/// The relationship types of a table part, Transitional and Strict.
const TABLE_TYPES: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/table",
];

/// A table of a sheet: its `ref` and the cells of its header rows.
///
/// The header cells hold the names of the table's columns (`tableColumn`'s
/// `name`); Excel repairs a workbook in which a header cell holds another
/// value, so the caller does not write a value to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SheetTable {
    /// The `ref` of the table.
    pub table: CellRange,
    /// The first `headerRowCount` rows of `table` (1 when the table part
    /// leaves `headerRowCount` out or its value is not a non-negative
    /// integer), over the columns of `table`; never
    /// more rows than `table` has. `None` for a table with no header row
    /// (`headerRowCount="0"`).
    pub header: Option<CellRange>,
}

/// The tables of the part at `index` of the package's parts, in the order of
/// its relationships; a table whose `ref` is not a range (or is left out) is
/// left out. `None` when a table part cannot be read: it is too large or its
/// zip entry is damaged (the package pushed the diagnostic) or its XML is not
/// well formed (pushed by `read`, located at the table part).
///
/// # Errors
///
/// [`WriteError::Io`] when reading the package fails.
pub(super) fn read<R: Read + Seek>(
    package: &mut Package<R>,
    index: usize,
    limits: &XmlLimits,
    diagnostics: &mut Diagnostics,
) -> Result<Option<Vec<SheetTable>>, WriteError> {
    let relationships =
        (package.parts().get(index).into_iter()).flat_map(|part| part.relationships());
    let targets: Vec<usize> = relationships
        .filter(|relationship| TABLE_TYPES.contains(&relationship.rel_type()))
        .filter_map(|relationship| match relationship.target() {
            Target::Internal(target) => Some(*target),
            Target::External(_) => None,
        })
        .collect();
    let mut tables = Vec::new();
    for target in targets {
        let Some(bytes) = package.read_xml_part(target, limits.max_bytes, diagnostics)? else {
            return Ok(None);
        };
        match ExistingTable::read(&bytes, limits) {
            Ok(found) => tables.extend(found.map(|found| SheetTable {
                table: found.range,
                header: found.header,
            })),
            Err(diagnostic) => {
                let name = (package.parts().get(target)).map(|part| part.name().as_str());
                let location = Location::default().with_part(name.unwrap_or_default());
                diagnostics.push(diagnostic, location);
                return Ok(None);
            }
        }
    }
    Ok(Some(tables))
}
