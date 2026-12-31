//! [`ExistingTable`]: what a table part the workbook had says of its table, and
//! which changes of [`TableEdit`](super::TableEdit) the part takes.

use super::child::{Purpose, TableChild};
use crate::sheet::{CellRange, Resolved, WrappedChildren, attribute, is_main};
use xlsx_graft_cell::unescaped;
use xlsx_graft_diagnostics::Diagnostic;
use xlsx_graft_package::PartName;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlLimits, XmlReader};

/// A table the workbook had (ECMA-376-1:2016 §18.5.1.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingTable {
    /// Its part.
    pub part: PartName,
    /// Its `ref`.
    pub range: CellRange,
    /// Its `headerRowCount`: 1 when it is left out or is not a number of rows (a
    /// value that is not a non-negative integer that fits 32 bits); 1 makes the
    /// caller refuse a value written to the first row of the `ref`.
    pub header_rows: u32,
    /// Whether it has a totals row: its `totalsRowCount` is there and is not 0.
    pub has_totals: bool,
    /// Whether its data is the cells of the worksheet: its `tableType` is left
    /// out or is `worksheet`, and not a query or an XML map.
    pub of_cells: bool,
    /// Whether it says that it shows an empty row to type in (`insertRow`).
    pub insert_row: bool,
    /// Whether the part can be given another range
    /// ([`TableChange::Extend`](super::TableChange::Extend)): not when it has a
    /// second `autoFilter`, or keeps its `autoFilter` in an
    /// `mc:AlternateContent`.
    pub extendable: bool,
    /// The names of its columns, from the left, with their `_xHHHH_` escapes
    /// undone, when the columns can be put in another order
    /// ([`TableChange::Replace`](super::TableChange::Replace)). `None` when the
    /// `tableColumn`s are not one for each column of the `ref`, one of them has
    /// no `name` or one that is longer than 255 UTF-16 code units, the part has a second `autoFilter` or `tableColumns`, keeps its
    /// `autoFilter`, its `sortState` or its `tableColumns` in an
    /// `mc:AlternateContent`, or has one as a child of its `autoFilter` or its
    /// `tableColumns`; and when the sheet has more than one table part, so that
    /// the names held are those of one.
    pub columns: Option<Vec<String>>,
}

impl ExistingTable {
    /// The table of the part `part`, whose bytes are `bytes`, read to its end;
    /// `None` when its root is not a `table` or its `ref` is left out or is not a
    /// range. `named` is whether to keep the names of its columns.
    ///
    /// # Errors
    ///
    /// The diagnostic of the XML that is not well formed.
    pub(crate) fn read(
        part: &PartName,
        bytes: &[u8],
        named: bool,
        limits: &XmlLimits,
    ) -> Result<Option<Self>, Diagnostic> {
        let mut reader = XmlReader::open(bytes, limits)?;
        let mut buf = Vec::new();
        let mut scan = Scan::new(named);
        let mut table = None;
        loop {
            let (start, opened) = match reader.read_event_into(&mut buf)? {
                Event::Start(start) => (start, true),
                Event::Empty(start) => (start, false),
                Event::End(_) => {
                    scan.depth = scan.depth.saturating_sub(1);
                    continue;
                }
                Event::Eof => return Ok(table.map(|table| scan.finish(table))),
                _ => continue,
            };
            let name = reader.resolve_element(start.name());
            if scan.depth == 0 && is_main(&name, "table") {
                table = of_root(part, &start);
            }
            scan.enter(&name, &start, opened, reader.offset());
            scan.depth += usize::from(opened);
        }
    }

    /// How many columns the `ref` has.
    fn width(&self) -> usize {
        let (first, last) = (self.range.first().column(), self.range.last().column());
        usize::from(last.saturating_sub(first)) + 1
    }
}

/// What the root `start` of the part `part` says, with no column.
fn of_root(part: &PartName, start: &BytesStart<'_>) -> Option<ExistingTable> {
    let value = |key| attribute(start, key).map(|text| text.trim().to_owned());
    let rows = |key| value(key).map(|text| text.parse::<u32>().ok());
    Some(ExistingTable {
        part: part.clone(),
        range: CellRange::parse(&value("ref")?).ok()?,
        header_rows: rows("headerRowCount").flatten().unwrap_or(1),
        // A count that is not a number is taken for a totals row.
        has_totals: rows("totalsRowCount").is_some_and(|count| count != Some(0)),
        of_cells: value("tableType").is_none_or(|kind| kind == "worksheet"),
        insert_row: value("insertRow").is_some_and(|flag| flag == "1" || flag == "true"),
        extendable: false,
        columns: None,
    })
}

/// The most columns a table has: those of a sheet.
const MOST_COLUMNS: usize = 16_384;

/// The most UTF-16 code units Excel takes in the name of a column. The names are
/// held until the session saves, so a longer one is not kept.
const MOST_NAME_UNITS: usize = 255;

/// What the scan reads of the children of the root.
struct Scan {
    /// The elements open: 0 outside the root.
    depth: usize,
    /// The children that each change does not see whole at the root.
    extending: WrappedChildren<TableChild>,
    replacing: WrappedChildren<TableChild>,
    /// How many `autoFilter`s and `tableColumns` the root has.
    filters: usize,
    lists: usize,
    /// Whether the last child of the root is a `tableColumns`.
    in_list: bool,
    /// The names of the `tableColumn`s; `None` when they are not to be kept, one
    /// has no `name` or too long a one, or they are more than a table has.
    names: Option<Vec<String>>,
}

impl Scan {
    fn new(named: bool) -> Self {
        Self {
            depth: 0,
            extending: WrappedChildren::default(),
            replacing: WrappedChildren::default(),
            filters: 0,
            lists: 0,
            in_list: false,
            names: named.then(Vec::new),
        }
    }

    /// The element `start`, of the name `name`, starts at `offset`; `opened` is
    /// whether it has an end tag.
    fn enter(
        &mut self,
        name: &Resolved<'_, '_>,
        start: &BytesStart<'_>,
        opened: bool,
        offset: u64,
    ) {
        let kind = TableChild::of(name);
        let place = (self.depth, opened);
        let read = |purpose: Purpose| kind.map(|kind| (kind, purpose.reach(kind)));
        (self.extending).enter(name, read(Purpose::Extend), place, offset);
        (self.replacing).enter(name, read(Purpose::Replace), place, offset);
        match self.depth {
            1 => {
                self.in_list = kind == Some(TableChild::TableColumns);
                self.filters += usize::from(kind == Some(TableChild::AutoFilter));
                self.lists += usize::from(self.in_list);
            }
            2 if self.in_list && is_main(name, "tableColumn") => {
                let name = attribute(start, "name").map(|name| unescaped(&name));
                let name = name.filter(|name| name.encode_utf16().nth(MOST_NAME_UNITS).is_none());
                let names = self.names.take().filter(|names| names.len() < MOST_COLUMNS);
                self.names = names.zip(name).map(|(mut names, name)| {
                    names.push(name);
                    names
                });
            }
            _ => {}
        }
    }

    /// The table `table`, with what its part takes.
    fn finish(self, table: ExistingTable) -> ExistingTable {
        let seen = |record: &WrappedChildren<TableChild>, purpose: Purpose| {
            record.first_of(purpose.rewrites()).is_none()
        };
        let extendable = self.filters <= 1 && seen(&self.extending, Purpose::Extend);
        let whole = extendable && self.lists == 1 && seen(&self.replacing, Purpose::Replace);
        let names = self.names.filter(|names| names.len() == table.width());
        ExistingTable {
            extendable,
            columns: names.filter(|_| whole),
            ..table
        }
    }
}

#[cfg(test)]
mod tests;
