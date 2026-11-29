//! What `cells-edit` reads of the first sheet's part, in one pass, before it
//! edits: the cells it may write over, the cells that hold a formula, the
//! ranges that array formulas and data tables own, the merged ranges, and the
//! ranges of the tables.

use super::tables;
use std::fs::File;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::{Diagnostics, Limit};
use xlsx_graft_package::{Package, PartName, Presence};
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlLimits, XmlReader, XmlVersion};

/// How many cells are kept to write a value over: five for the values and one
/// for the cell format.
pub(super) const WANTED: usize = 6;

/// What the part holds that the edits need.
#[derive(Debug, Default)]
pub(super) struct Scan {
    /// The first [`WANTED`] cells, in the order of the part, that hold a value
    /// and no formula and are not in a range of an array formula or a data
    /// table read before them.
    pub(super) values: Vec<CellRef>,
    /// Each cell that holds a formula.
    pub(super) formulas: Vec<CellRef>,
    /// The `ref` of each array formula and data table.
    pub(super) owned: Vec<CellRange>,
    /// The `ref` of each `mergeCell` that reads as a range.
    pub(super) merges: Vec<CellRange>,
    /// The `ref` of each table of the sheet; `None` when a table part cannot
    /// be read, so that no cell is known to be outside the tables.
    tables: Option<Vec<CellRange>>,
}

/// The `c` being read: its depth, its cell, and what its children hold.
struct Cell {
    depth: usize,
    at: Option<CellRef>,
    value: bool,
    formula: bool,
}

/// The value of the attribute `key` of `start`, as the reader normalizes it.
pub(super) fn attribute(start: &BytesStart<'_>, key: &str) -> Option<String> {
    let found = start.attributes().flatten().find(|a| a.key.as_ref() == key);
    let value = found?.normalized_value(XmlVersion::Implicit1_0).ok()?;
    Some(value.trim().to_owned())
}

/// Whether the ranges `a` and `b` share a cell.
pub(super) fn overlap(a: CellRange, b: CellRange) -> bool {
    let (a, b) = ((a.first(), a.last()), (b.first(), b.last()));
    a.0.column() <= b.1.column()
        && b.0.column() <= a.1.column()
        && a.0.row() <= b.1.row()
        && b.0.row() <= a.1.row()
}

impl Scan {
    /// Whether the `ref` of every table of the sheet is known.
    pub(super) fn tables_known(&self) -> bool {
        self.tables.is_some()
    }

    /// True when `range` shares a cell with a table of the sheet, or when the
    /// tables of the sheet are not known.
    pub(super) fn touches_tables(&self, range: CellRange) -> bool {
        let tables = self.tables.as_ref();
        tables.is_none_or(|tables| tables.iter().any(|table| overlap(*table, range)))
    }

    /// The element `start` of local name `name`, at depth `depth` (0 for the
    /// root), is read. `cell` is the `c` being read, if any.
    fn enter(&mut self, name: &str, start: &BytesStart<'_>, depth: usize, cell: &mut Option<Cell>) {
        match (name, cell.as_mut()) {
            ("c", _) => {
                let at = attribute(start, "r").and_then(|r| CellRef::parse(&r).ok());
                *cell = Some(Cell {
                    depth,
                    at,
                    value: false,
                    formula: false,
                });
            }
            ("f", Some(c)) if depth == c.depth + 1 => {
                c.formula = true;
                let owns = matches!(
                    attribute(start, "t").as_deref(),
                    Some("array" | "dataTable")
                );
                let range = attribute(start, "ref").and_then(|r| CellRange::parse(&r).ok());
                self.owned.extend(range.filter(|_| owns));
            }
            ("v" | "is", Some(c)) if depth == c.depth + 1 => c.value = true,
            ("mergeCell", _) => {
                let range = attribute(start, "ref").and_then(|r| CellRange::parse(&r).ok());
                self.merges.extend(range);
            }
            _ => {}
        }
    }

    /// The `c` `cell` ends.
    fn leave(&mut self, cell: &Cell) {
        let Some(at) = cell.at else { return };
        if cell.formula {
            self.formulas.push(at);
        } else if cell.value
            && self.values.len() < WANTED
            && !self.touches_tables(CellRange::new(at, at))
            && !self
                .owned
                .iter()
                .any(|range| overlap(*range, CellRange::new(at, at)))
        {
            self.values.push(at);
        }
    }
}

/// Reads the part `bytes`, given the `tables` of its sheet; what it holds up
/// to a problem in its XML is kept.
fn read(bytes: &[u8], tables: Option<Vec<CellRange>>) -> Scan {
    let mut scan = Scan {
        tables,
        ..Scan::default()
    };
    let opened = XmlReader::open(bytes, &XmlLimits::default());
    let Ok(mut reader) = opened else { return scan };
    let (mut buf, mut depth, mut cell) = (Vec::new(), 0_usize, None::<Cell>);
    while let Ok(event) = reader.read_event_into(&mut buf)
        && !matches!(event, Event::Eof)
    {
        match &event {
            Event::Start(start) | Event::Empty(start) => {
                let name = reader.resolve_element(start.name()).1;
                scan.enter(name.as_ref(), start, depth, &mut cell);
                if matches!(event, Event::Empty(_)) {
                    // An empty element has no children, so a `c` ends here.
                    scan.close(&mut cell, depth);
                } else {
                    depth += 1;
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                scan.close(&mut cell, depth);
            }
            _ => {}
        }
        buf.clear();
    }
    scan
}

impl Scan {
    /// An element at depth `depth` ends: the `c` being read, if it is that
    /// element.
    fn close(&mut self, cell: &mut Option<Cell>, depth: usize) {
        if let Some(done) = cell.take_if(|c| c.depth == depth) {
            self.leave(&done);
        }
    }
}

/// Reads the first sheet's part `part` and the tables of the sheet; nothing
/// when the part cannot be read (the tables are then not known).
pub(super) fn scan(package: &mut Package<File>, part: &PartName) -> Scan {
    let tables = tables::read(package, part);
    let tables = tables.map(|tables| tables.iter().map(|table| table.range).collect());
    let found = package.find(part);
    let Presence::Part(index) = found else { return Scan::default() };
    let limit = Limit::default_of(XmlLimits::DEFAULT_MAX_BYTES);
    let bytes = (package.read_xml_part(index, limit, &mut Diagnostics::new())).ok();
    read(&bytes.flatten().unwrap_or_default(), tables)
}
