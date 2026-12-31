//! [`ExistingTable`]: what the part of a table the workbook has says of its
//! range and its columns (ECMA-376-1:2016 §18.5.1.2).

use super::walk::{Place, Walk};
use crate::sheet::{CellRange, attribute};
use xlsx_graft_cell::{CellRef, unescaped};
use xlsx_graft_diagnostics::Diagnostic;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlLimits, XmlReader};

/// The range of a table, its header rows and its columns, read from its part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExistingTable {
    /// The `ref` of the root.
    pub(crate) range: CellRange,
    /// The cells of the header rows; `None` for a table with none.
    pub(crate) header: Option<CellRange>,
    /// Whether its `insertRow` is true.
    pub(crate) insert_row: bool,
    /// The names of its columns, when its range can be changed; `None` when it
    /// has a totals row, when its rows come from a query or an XML map, when it
    /// has more header rows than rows (`headerRowCount`), and when its part is
    /// not of the form of the schema ([`Walk`]).
    pub(crate) columns: Option<Vec<String>>,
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
        let mut reader = XmlReader::open(bytes, limits)?;
        let mut buf = Vec::new();
        let mut walk = Walk::default();
        let mut root = None;
        let mut columns = Some(Vec::new());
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
                    let name = attribute(&start, "name").map(|name| unescaped(&name));
                    columns = columns.zip(name).and_then(with_name);
                }
                Ok(Place::Child(_) | Place::Other) => {}
                Err(_) => columns = None,
            }
        }
        Ok(root.map(|root| Self {
            columns: columns.filter(|_| root.columns.is_some()),
            ..root
        }))
    }

    /// The table whose root is `start`, with no column (`None` when the
    /// attributes of the root say that its range cannot be changed); `None`
    /// when `start` has no `ref` that is a range.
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
            columns: (!totals && !bound && fits).then(Vec::new),
        })
    }
}

/// `columns` with `name` after them; `None` past the most columns a sheet has.
fn with_name((mut columns, name): (Vec<String>, String)) -> Option<Vec<String>> {
    columns.push(name);
    (columns.len() <= MAX_COLUMNS).then_some(columns)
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
