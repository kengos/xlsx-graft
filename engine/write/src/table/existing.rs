//! [`ExistingTable`]: what the part of a table the workbook has says of its
//! range, and the names of its columns, read apart because they are kept only
//! while they are compared (ECMA-376-1:2016 §18.5.1.2).

use super::walk::{Place, Walk};
use crate::sheet::{CellRange, attribute};
use xlsx_graft_cell::{CellRef, unescaped};
use xlsx_graft_diagnostics::Diagnostic;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlLimits, XmlReader};

/// The range of a table and its header rows, read from its part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExistingTable {
    /// The `ref` of the root.
    pub(crate) range: CellRange,
    /// The cells of the header rows; `None` for a table with none.
    pub(crate) header: Option<CellRange>,
    /// Whether its `insertRow` is true.
    pub(crate) insert_row: bool,
    /// Whether its range can be changed: it has no totals row, its rows do not
    /// come from a query or an XML map, it has no more header rows than rows
    /// (`headerRowCount`), and its part is of the form of the schema
    /// ([`Walk`]), each of its columns, no more than a sheet has, with a name.
    pub(crate) resizable: bool,
}

/// The most columns a sheet has.
const MAX_COLUMNS: usize = 16_384;

impl ExistingTable {
    /// The table of the part `bytes`, read to its end; `None` when its root is
    /// not a `table` of the main namespace, or has no `ref` that is a range.
    ///
    /// Its `headerRowCount` is 1 when it is left out or is not a number of rows
    /// (a value that is not a non-negative integer that fits 32 bits); 1 makes
    /// the caller refuse a value written to the first row of the `ref`.
    ///
    /// # Errors
    ///
    /// The diagnostic of XML that is not well formed or is past `limits`.
    pub(crate) fn read(bytes: &[u8], limits: &XmlLimits) -> Result<Option<Self>, Diagnostic> {
        Self::read_with(bytes, limits, |_| ())
    }

    /// The names of the columns of the table of the part `bytes`, from the
    /// left, with their escapes undone. They are those of all its columns when
    /// the table is `resizable`; of another one, a column with no name and
    /// those past the most a sheet has are left out.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub(crate) fn column_names(
        bytes: &[u8],
        limits: &XmlLimits,
    ) -> Result<Vec<String>, Diagnostic> {
        let mut names = Vec::new();
        Self::read_with(bytes, limits, |name| names.push(unescaped(name)))?;
        Ok(names)
    }

    /// As [`read`](Self::read), with each column's name, as the part has it,
    /// given to `column`, for no more columns than a sheet has.
    fn read_with(
        bytes: &[u8],
        limits: &XmlLimits,
        mut column: impl FnMut(&str),
    ) -> Result<Option<Self>, Diagnostic> {
        let mut reader = XmlReader::open(bytes, limits)?;
        let mut buf = Vec::new();
        let mut walk = Walk::default();
        let mut root = None;
        let (mut columns, mut formed) = (0_usize, true);
        loop {
            let (start, opened) = match reader.read_event_into(&mut buf)? {
                Event::Start(start) => (start, true),
                Event::Empty(start) => (start, false),
                Event::End(_) => {
                    walk.leave();
                    continue;
                }
                Event::Eof => break,
                _ => continue,
            };
            match walk.enter(&reader.resolve_element(start.name()), opened) {
                Ok(Place::Root) => root = Self::of_root(&start),
                Ok(Place::Column) => {
                    columns = columns.saturating_add(1);
                    let name = attribute(&start, "name").filter(|_| columns <= MAX_COLUMNS);
                    formed &= name.is_some();
                    name.iter().for_each(|name| column(name));
                }
                Ok(Place::Child(_) | Place::Other) => {}
                Err(_) => formed = false,
            }
        }
        Ok(root.map(|root| Self {
            resizable: root.resizable && formed,
            ..root
        }))
    }

    /// The table whose root is `start`, `resizable` when the attributes of the
    /// root say nothing against it; `None` when `start` has no `ref` that is a
    /// range.
    fn of_root(start: &BytesStart<'_>) -> Option<Self> {
        let value = |key| attribute(start, key).map(|text| text.trim().to_owned());
        let range = CellRange::parse(&value("ref")?).ok()?;
        let rows = value("headerRowCount").and_then(|text| text.parse::<u32>().ok());
        let totals = value("totalsRowCount").is_some_and(|text| text.parse::<u32>() != Ok(0));
        let bound = value("tableType").is_some_and(|text| text != "worksheet");
        let insert_row = value("insertRow");
        // With more header rows than rows, a longer range would have more of
        // them than the header read.
        let held = (range.last().row()).abs_diff(range.first().row());
        let fits = rows.is_none_or(|rows| rows <= held.saturating_add(1));
        Some(Self {
            range,
            header: header_of(range, rows.unwrap_or(1)),
            insert_row: insert_row.is_some_and(|text| text == "1" || text == "true"),
            resizable: !totals && !bound && fits,
        })
    }
}

/// The first `rows` rows of `table`, over its columns, as the header rows;
/// `None` for 0 rows, and never more rows than `table` has.
fn header_of(table: CellRange, rows: u32) -> Option<CellRange> {
    let first = table.first();
    let last_row = (first.row().saturating_add(rows.checked_sub(1)?)).min(table.last().row());
    let end = CellRef::new(table.last().column(), last_row);
    end.map(|end| CellRange::new(first, end))
}

#[cfg(test)]
mod tests;
