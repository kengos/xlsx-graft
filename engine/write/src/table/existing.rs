//! [`ExistingTable`]: what a table part the workbook had says of its table.

use crate::sheet::{CellRange, attribute, is_main};
use xlsx_graft_diagnostics::Diagnostic;
use xlsx_graft_xml::events::Event;
use xlsx_graft_xml::{XmlLimits, XmlReader};

/// A table the workbook had, as the root of its part (ECMA-376-1:2016
/// §18.5.1.2) says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExistingTable {
    /// Its `ref`.
    pub(crate) range: CellRange,
    /// Its `headerRowCount`: 1 when it is left out or is not a number of rows (a
    /// value that is not a non-negative integer that fits 32 bits); 1 makes the
    /// caller refuse a value written to the first row of the `ref`.
    pub(crate) header_rows: u32,
}

impl ExistingTable {
    /// The table of the part `bytes`, read to its end; `None` when its root is
    /// not a `table` or its `ref` is left out or is not a range.
    ///
    /// # Errors
    ///
    /// The diagnostic of the XML that is not well formed.
    pub(crate) fn read(bytes: &[u8], limits: &XmlLimits) -> Result<Option<Self>, Diagnostic> {
        let mut reader = XmlReader::open(bytes, limits)?;
        let mut buf = Vec::new();
        let mut table = None;
        let mut first = true;
        loop {
            match reader.read_event_into(&mut buf)? {
                Event::Start(start) | Event::Empty(start) => {
                    if first && is_main(&reader.resolve_element(start.name()), "table") {
                        let rows = attribute(&start, "headerRowCount")
                            .and_then(|text| text.trim().parse::<u32>().ok());
                        table = attribute(&start, "ref")
                            .and_then(|text| CellRange::parse(text.trim()).ok())
                            .map(|range| Self {
                                range,
                                header_rows: rows.unwrap_or(1),
                            });
                    }
                    first = false;
                }
                Event::Eof => return Ok(table),
                _ => {}
            }
        }
    }
}
