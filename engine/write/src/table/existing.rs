//! [`ExistingTable`]: what a table part the workbook had says of its table, and
//! which changes of [`TableEdit`](super::TableEdit) the part takes.
//! `existing/order.rs` compares the names of its columns with a header row.

mod order;

pub use order::HeaderOrder;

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
    /// Whether its columns can be put in another order
    /// ([`TableChange::Replace`](super::TableChange::Replace)), which
    /// [`column_order`](Self::column_order) gives: not when the `tableColumn`s
    /// are not one for each column of the `ref`, one of them has no `name` or
    /// one that is longer than 255 UTF-16 code units, or the part has a second
    /// `autoFilter` or `tableColumns`, keeps its `autoFilter`, its `sortState`
    /// or its `tableColumns` in an `mc:AlternateContent`, or has one as a child
    /// of its `autoFilter` or its `tableColumns`.
    pub reorderable: bool,
}

impl ExistingTable {
    /// The table of the part `part`, whose bytes are `bytes`, read to its end;
    /// `None` when its root is not a `table` or its `ref` is left out or is not a
    /// range. No name of a column is kept.
    ///
    /// # Errors
    ///
    /// The diagnostic of the XML that is not well formed.
    pub(crate) fn read(
        part: &PartName,
        bytes: &[u8],
        limits: &XmlLimits,
    ) -> Result<Option<Self>, Diagnostic> {
        scan(part, bytes, limits, |_| {})
    }

    /// How many columns the `ref` has.
    fn width(&self) -> usize {
        let (first, last) = (self.range.first().column(), self.range.last().column());
        usize::from(last.saturating_sub(first)) + 1
    }
}

/// As [`ExistingTable::read`], and gives `named` each name of a `tableColumn` as
/// it is read, its `_xHHHH_` escapes undone: from the left, those that Excel
/// takes in the name of a column and no other.
pub(super) fn scan(
    part: &PartName,
    bytes: &[u8],
    limits: &XmlLimits,
    mut named: impl FnMut(&str),
) -> Result<Option<ExistingTable>, Diagnostic> {
    let mut reader = XmlReader::open(bytes, limits)?;
    let mut buf = Vec::new();
    let mut scan = Scan::default();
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
        if let Some(name) = scan.enter(&name, &start, opened, reader.offset()) {
            named(&name);
        }
        scan.depth += usize::from(opened);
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
        reorderable: false,
    })
}

/// The most UTF-16 code units Excel takes in the name of a column. A table with
/// a longer one is none that Excel wrote, and its columns are not put in order.
const MOST_NAME_UNITS: usize = 255;

/// What the scan reads of the children of the root.
#[derive(Default)]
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
    /// How many `tableColumn`s have a `name` that Excel takes, and how many have
    /// none or too long a one.
    names: usize,
    unnamed: usize,
}

impl Scan {
    /// The element `start`, of the name `name`, starts at `offset`; `opened` is
    /// whether it has an end tag. Gives the name of a `tableColumn`, when it is
    /// one that Excel takes.
    fn enter(
        &mut self,
        name: &Resolved<'_, '_>,
        start: &BytesStart<'_>,
        opened: bool,
        offset: u64,
    ) -> Option<String> {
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
                None
            }
            2 if self.in_list && is_main(name, "tableColumn") => {
                let name = attribute(start, "name").map(|name| unescaped(&name));
                let name = name.filter(|name| name.encode_utf16().nth(MOST_NAME_UNITS).is_none());
                self.names += usize::from(name.is_some());
                self.unnamed += usize::from(name.is_none());
                name
            }
            _ => None,
        }
    }

    /// The table `table`, with what its part takes.
    fn finish(self, table: ExistingTable) -> ExistingTable {
        let seen = |record: &WrappedChildren<TableChild>, purpose: Purpose| {
            record.first_of(purpose.rewrites()).is_none()
        };
        let extendable = self.filters <= 1 && seen(&self.extending, Purpose::Extend);
        let whole = extendable && self.lists == 1 && seen(&self.replacing, Purpose::Replace);
        let named = self.unnamed == 0 && self.names == table.width();
        ExistingTable {
            extendable,
            reorderable: whole && named,
            ..table
        }
    }
}

#[cfg(test)]
mod tests;
