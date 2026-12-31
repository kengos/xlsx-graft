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
use xlsx_graft_package::{Package, PartName, Target};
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

/// The tables of a sheet.
pub(super) struct SheetTables {
    /// Those whose `ref` is a range, in the order of the sheet's relationships.
    pub(super) ranged: Vec<ExistingTable>,
    /// Whether every table part gave a range: `false` when `ranged` leaves one out.
    pub(super) all_ranged: bool,
}

/// The tables of the part at `index` of the package's parts. `None` when
/// a table part cannot be read: it is too large or its zip entry is damaged (the
/// package pushed the diagnostic) or its XML is not well formed (pushed by `read`,
/// located at the table part).
///
/// # Errors
///
/// [`WriteError::Io`] when reading the package fails.
pub(super) fn read<R: Read + Seek>(
    package: &mut Package<R>,
    index: usize,
    limits: &XmlLimits,
    diagnostics: &mut Diagnostics,
) -> Result<Option<SheetTables>, WriteError> {
    let relationships =
        (package.parts().get(index).into_iter()).flat_map(|part| part.relationships());
    let targets: Vec<(usize, PartName)> = relationships
        .filter(|relationship| TABLE_TYPES.contains(&relationship.rel_type()))
        .filter_map(|relationship| match relationship.target() {
            Target::Internal(target) => {
                let part = package.parts().get(*target)?;
                Some((*target, part.name().clone()))
            }
            Target::External(_) => None,
        })
        .collect();
    let mut tables = SheetTables {
        ranged: Vec::new(),
        all_ranged: true,
    };
    for (target, part) in targets {
        let Some(bytes) = package.read_xml_part(target, limits.max_bytes, diagnostics)? else {
            return Ok(None);
        };
        match ExistingTable::read(&part, &bytes, limits) {
            Ok(table) => {
                tables.all_ranged &= table.is_some();
                tables.ranged.extend(table);
            }
            Err(diagnostic) => {
                diagnostics.push(diagnostic, Location::default().with_part(part.as_str()));
                return Ok(None);
            }
        }
    }
    Ok(Some(tables))
}

/// The header rows of each of `tables` that has them.
pub(super) fn headers(tables: &[ExistingTable]) -> Vec<TableHeader> {
    let header = |table: &ExistingTable| {
        let header = header_of(table.range, table.header_rows)?;
        let table = table.range;
        Some(TableHeader { table, header })
    };
    tables.iter().filter_map(header).collect()
}

/// The first `rows` rows of `table`, over its columns, as the header rows;
/// `None` for 0 rows, and never more rows than `table` has.
fn header_of(table: CellRange, rows: u32) -> Option<CellRange> {
    let first = table.first();
    let last_row = (first.row().saturating_add(rows.checked_sub(1)?)).min(table.last().row());
    let end = CellRef::new(table.last().column(), last_row);
    end.map(|end| CellRange::new(first, end))
}
