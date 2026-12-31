//! The `ref` of each table of a sheet, and the header rows of each table that
//! has them, from each table part the sheet's Relationships part targets, which
//! `table/existing.rs` reads. `merge` refuses a range that
//! overlaps a `ref`, `SheetEdit::table_ranges` gives the `ref`s to the caller
//! that sets a filter, and [`TableHeader`] gives the caller the header cells,
//! to which the caller refuses to write a value.

use crate::error::WriteError;
use crate::sheet::CellRange;
use crate::table::ExistingTable;
use std::io::{Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::{Diagnostics, Location};
use xlsx_graft_package::{Package, Target};
use xlsx_graft_xml::XmlLimits;

/// The relationship types of a table part, Transitional and Strict.
const TABLE_TYPES: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/table",
];

/// A table of a sheet that has a header row: its `ref` and the cells of its
/// header rows.
///
/// The header cells hold the names of the table's columns (`tableColumn`'s
/// `name`); Excel repairs a workbook in which a header cell holds another
/// value, so the caller does not write a value to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableHeader {
    /// The `ref` of the table.
    pub table: CellRange,
    /// The first `headerRowCount` rows of `table` (1 when the table part
    /// leaves `headerRowCount` out or its value is not a non-negative
    /// integer), over the columns of `table`; never
    /// more rows than `table` has.
    pub header: CellRange,
}

/// What the tables of a sheet give: the `ref` of each, and the header rows of
/// each that has them.
pub(super) struct Tables {
    pub(super) refs: Vec<CellRange>,
    pub(super) headers: Vec<TableHeader>,
}

/// The `ref`s of the tables of the part at `index` of the package's parts,
/// in the order of its relationships, and the header rows of those that have
/// them; a table whose `ref` is not a range (or is left out) is left out of
/// both. `None` when a table part cannot be read: it is too large or its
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
) -> Result<Option<Tables>, WriteError> {
    let relationships =
        (package.parts().get(index).into_iter()).flat_map(|part| part.relationships());
    let targets: Vec<usize> = relationships
        .filter(|relationship| TABLE_TYPES.contains(&relationship.rel_type()))
        .filter_map(|relationship| match relationship.target() {
            Target::Internal(target) => Some(*target),
            Target::External(_) => None,
        })
        .collect();
    let mut tables = Tables {
        refs: Vec::new(),
        headers: Vec::new(),
    };
    for target in targets {
        let Some(bytes) = package.read_xml_part(target, limits.max_bytes, diagnostics)? else {
            return Ok(None);
        };
        match ExistingTable::read(&bytes, limits) {
            Ok(Some(ExistingTable { range, header_rows })) => {
                tables.refs.push(range);
                let header = header_of(range, header_rows);
                (tables.headers).extend(header.map(|header| TableHeader {
                    table: range,
                    header,
                }));
            }
            Ok(None) => {}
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

/// The first `rows` rows of `table`, over its columns, as the header rows;
/// `None` for 0 rows, and never more rows than `table` has.
fn header_of(table: CellRange, rows: u32) -> Option<CellRange> {
    let first = table.first();
    let last_row = (first.row().saturating_add(rows.checked_sub(1)?)).min(table.last().row());
    let end = CellRef::new(table.last().column(), last_row);
    end.map(|end| CellRange::new(first, end))
}
