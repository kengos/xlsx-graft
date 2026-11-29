//! The `ref` of each table of the first sheet: the root `table` of each table
//! part the sheet's Relationships part targets. Excel repairs a table whose
//! header cell does not hold the string that is the `name` of its
//! `tableColumn`, so `cells-edit` writes over no cell of a table's range.

use super::scan::attribute;
use std::fs::File;
use xlsx_graft_diagnostics::{Diagnostics, Limit};
use xlsx_graft_package::{Package, PartName, Presence, Target};
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_xml::events::Event;
use xlsx_graft_xml::{XmlLimits, XmlReader};

/// The relationship types of a table part, Transitional and Strict.
const TABLE_TYPES: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/table",
];

/// A table of the sheet, as its part's root says.
#[derive(Debug, Clone, Copy)]
pub(super) struct Table {
    /// The `ref`: the header row, the body and the totals row.
    pub(super) range: CellRange,
    /// Whether the table has a totals row (`totalsRowCount` above 0).
    pub(super) totals: bool,
}

/// The `ref` and totals row of the root of the table part `bytes`; `None`
/// when the XML cannot be read, the root is not a `table`, or its `ref` is not
/// a range.
fn table_root(bytes: &[u8]) -> Option<Table> {
    let mut reader = XmlReader::open(bytes, &XmlLimits::default()).ok()?;
    let mut buf = Vec::new();
    let mut root = None;
    while let Ok(event) = reader.read_event_into(&mut buf)
        && !matches!(event, Event::Eof)
    {
        if let Event::Start(start) | Event::Empty(start) = &event {
            let name = reader.resolve_element(start.name()).1;
            let name: &str = name.as_ref();
            let range = attribute(start, "ref").and_then(|r| CellRange::parse(&r).ok());
            let totals = attribute(start, "totalsRowCount").and_then(|n| n.parse::<u32>().ok());
            let totals = totals.is_some_and(|count| count > 0);
            root = range
                .map(|range| Table { range, totals })
                .filter(|_| name == "table");
            break;
        }
        buf.clear();
    }
    root
}

/// The tables of the sheet whose part is `part`, in the order
/// of its relationships (an external target is not a table part). `None` when
/// not every relationship of the sheet's Relationships part is known (the
/// part cannot be read, has more relationships than are read, or a
/// relationship was left out), or a table part cannot be read, or is not a
/// `table` with a `ref` that is a range: the sheet then has tables whose
/// ranges are not known.
pub(super) fn read(package: &mut Package<File>, part: &PartName) -> Option<Vec<Table>> {
    let Presence::Part(index) = package.find(part) else { return None };
    let sheet = package.parts().get(index)?;
    let known = sheet.relationships_known().then_some(sheet)?;
    let targets: Vec<usize> = (known.relationships().iter())
        .filter(|relationship| TABLE_TYPES.contains(&relationship.rel_type()))
        .filter_map(|relationship| match relationship.target() {
            Target::Internal(target) => Some(*target),
            Target::External(_) => None,
        })
        .collect();
    let mut refs = Vec::new();
    for target in targets {
        let limit = Limit::default_of(XmlLimits::DEFAULT_MAX_BYTES);
        let bytes = package.read_xml_part(target, limit, &mut Diagnostics::new());
        refs.push(table_root(&bytes.ok().flatten()?)?);
    }
    Some(refs)
}
