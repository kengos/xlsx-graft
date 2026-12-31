//! [`SheetTable`]: the `ref` of each table of a sheet, and its header rows when
//! it has them, read from each table part the sheet's Relationships part
//! targets (`table/existing.rs`). `merge` refuses a range that overlaps a
//! `ref`, and the caller refuses to write a value to the header cells.

use super::SheetEdit;
use crate::error::WriteError;
use crate::sheet::CellRange;
use crate::table::ExistingTable;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostic, Diagnostics, Location};
use xlsx_graft_package::{Package, PartName, Target};
use xlsx_graft_xml::XmlLimits;

/// The relationship types of a table part, Transitional and Strict.
const TABLE_TYPES: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/table",
];

/// A table of a sheet: its part, its `ref`, the cells of its header rows and
/// its columns.
///
/// The header cells hold the names of the table's columns (`tableColumn`'s
/// `name`); Excel repairs a workbook in which a header cell holds another
/// value, so the caller does not write a value to them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetTable {
    /// The table part.
    pub part: PartName,
    /// The `ref` of the table.
    pub table: CellRange,
    /// The first `headerRowCount` rows of `table` (1 when the table part
    /// leaves `headerRowCount` out or its value is not a non-negative
    /// integer), over the columns of `table`; never
    /// more rows than `table` has. `None` for a table with no header row
    /// (`headerRowCount="0"`).
    pub header: Option<CellRange>,
    /// Whether the table has no row but an empty one that Excel shows for the
    /// first row (`insertRow`).
    pub insert_row: bool,
    /// The names of the columns of the table, from the left, when a
    /// [`TableEdit`](crate::table::TableEdit) can change its range. `None` for
    /// a table with a totals row (`totalsRowCount`), one whose rows come from
    /// a query or an XML map (`tableType`), one with more header rows than rows
    /// (`headerRowCount`), and one whose part is not of the
    /// form of the schema: a child of the root or of `tableColumns` that is
    /// out of order, given twice, unknown or in an `mc:AlternateContent`, or a
    /// column with no name. The names are not compared with the header cells,
    /// nor their number with the columns of `table`.
    pub columns: Option<Vec<String>>,
}

impl SheetEdit {
    /// Gives the table at the position `index` of [`tables`](Self::tables) the
    /// range `range`, which the ranges of later calls ([`merge`](Self::merge),
    /// [`merge_all`](Self::merge_all) and
    /// [`set_auto_filter`](Self::set_auto_filter)) are then compared with; does
    /// nothing for a position that has no table. The ranges of the calls before
    /// are not compared, nor those the part has.
    ///
    /// The part of the table is not written: the caller gives the same range to
    /// a [`TableEdit`](crate::table::TableEdit) of the part, in the same
    /// `PackageEdit`.
    pub fn set_table_range(&mut self, index: usize, range: CellRange) {
        let table = self.tables.get_mut(index);
        table.into_iter().for_each(|table| table.table = range);
        self.merges.set_table(index, range);
    }
}

/// The tables of the part at `index` of the package's parts, in the order of
/// its relationships; a table whose `ref` is not a range (or is left out) is
/// left out. A part that more than one relationship targets is read once, and
/// its table is in the list for each of them. `None` when a table part cannot
/// be read ([`parsed`]).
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
    let mut read: HashMap<usize, Option<SheetTable>> = HashMap::new();
    let mut tables = Vec::new();
    for target in targets {
        let table = match read.entry(target) {
            Entry::Occupied(read) => read.into_mut(),
            Entry::Vacant(unread) => {
                let found = parsed(package, target, limits, diagnostics, ExistingTable::read)?;
                let Some(found) = found else {
                    return Ok(None);
                };
                let part = package.parts().get(target).map(|part| part.name().clone());
                unread.insert(part.zip(found).map(|(part, found)| SheetTable {
                    part,
                    table: found.range,
                    header: found.header,
                    insert_row: found.insert_row,
                    columns: found.columns,
                }))
            }
        };
        tables.extend(table.clone());
    }
    Ok(Some(tables))
}

/// What `parse` reads of the table part at `index` of the package's parts.
/// `None` when the part cannot be read: it is too large or its zip entry is
/// damaged (the package pushed the diagnostic) or `parse` refuses its XML
/// (pushed here, located at the part).
///
/// # Errors
///
/// [`WriteError::Io`] when reading the package fails.
fn parsed<R: Read + Seek, T>(
    package: &mut Package<R>,
    index: usize,
    limits: &XmlLimits,
    diagnostics: &mut Diagnostics,
    parse: impl FnOnce(&[u8], &XmlLimits) -> Result<T, Diagnostic>,
) -> Result<Option<T>, WriteError> {
    let Some(bytes) = package.read_xml_part(index, limits.max_bytes, diagnostics)? else {
        return Ok(None);
    };
    match parse(&bytes, limits) {
        Ok(found) => Ok(Some(found)),
        Err(diagnostic) => {
            let part = package.parts().get(index);
            let location = part.map(|part| Location::default().with_part(part.name().as_str()));
            diagnostics.push(diagnostic, location.unwrap_or_default());
            Ok(None)
        }
    }
}
