//! [`ExistingTable`]: what the part of a table the workbook has says of its
//! range (ECMA-376-1:2016 §18.5.1.2).

use crate::sheet::{CellRange, attribute, is_main};
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::Diagnostic;
use xlsx_graft_xml::events::Event;
use xlsx_graft_xml::{XmlLimits, XmlReader};

/// The range of a table and its header rows, read from its part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExistingTable {
    /// The `ref` of the root.
    pub(crate) range: CellRange,
    /// The cells of the header rows; `None` for a table with none.
    pub(crate) header: Option<CellRange>,
}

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
        let mut root = None;
        let mut first = true;
        loop {
            match reader.read_event_into(&mut buf)? {
                Event::Start(start) | Event::Empty(start) => {
                    if first && is_main(&reader.resolve_element(start.name()), "table") {
                        let rows = attribute(&start, "headerRowCount")
                            .and_then(|text| text.trim().parse::<u32>().ok());
                        root = attribute(&start, "ref")
                            .and_then(|text| CellRange::parse(text.trim()).ok())
                            .map(|range| Self {
                                range,
                                header: header_of(range, rows.unwrap_or(1)),
                            });
                    }
                    first = false;
                }
                Event::Eof => return Ok(root),
                _ => {}
            }
        }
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
