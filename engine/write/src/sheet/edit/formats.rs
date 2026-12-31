//! `SheetEdit::part_cell_formats`: the `s` of the cells of the part as it was
//! read, which the calls on the edit do not change.

use super::SheetEdit;
use super::name::is_main;
use super::tag::attribute;
use crate::error::WriteError;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufReader, Read, Seek};
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Package, Presence};
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlStreamError, XmlStreamReader};

/// Where the scan of the part is, and what it found.
struct Scan<'a> {
    /// The cells asked for.
    asked: &'a BTreeSet<CellRef>,
    /// The last row of the cells asked for: reading stops at the first row
    /// after it.
    last_row: u32,
    /// The elements open: 0 outside the root.
    depth: usize,
    /// Whether the `sheetData` is open.
    in_data: bool,
    /// The number of the last `row` read, 0 before the first.
    row: u32,
    /// The column of the last `c` read in the row, 0 before the first.
    column: u16,
    found: BTreeMap<CellRef, u32>,
}

impl Scan<'_> {
    /// The element `start` starts at the current depth; `opened` is whether it
    /// has an end tag. `false` when the rows asked for are read.
    fn enter<R: io::BufRead>(
        &mut self,
        reader: &XmlStreamReader<R>,
        start: &BytesStart<'_>,
        opened: bool,
    ) -> bool {
        let is = |local| is_main(&reader.resolve_element(start.name()), local);
        match self.depth {
            1 if is("sheetData") => self.in_data = opened,
            2 if self.in_data && is("row") => return self.row(start),
            3 if self.in_data && is("c") => self.cell(start),
            _ => {}
        }
        true
    }

    /// The `row` `start`: its `r`, or the number after the row before it.
    /// `false` when it is past the last row asked for.
    fn row(&mut self, start: &BytesStart<'_>) -> bool {
        let number = attribute(start, "r").and_then(|text| text.trim().parse::<u32>().ok());
        self.row = number.unwrap_or(self.row.saturating_add(1));
        self.column = 0;
        self.row <= self.last_row
    }

    /// The `c` `start`: its `r`, or the cell after the one before it in the
    /// row. A cell asked for is given its `s`, 0 when it has none or it is not
    /// a number.
    fn cell(&mut self, start: &BytesStart<'_>) {
        let at = match attribute(start, "r") {
            Some(text) => CellRef::parse(text.trim()).ok(),
            None => CellRef::new(self.column.saturating_add(1), self.row),
        };
        let Some(at) = at else { return };
        self.column = at.column();
        if self.asked.contains(&at) {
            let style = attribute(start, "s").and_then(|s| s.trim().parse().ok());
            self.found.insert(at, style.unwrap_or(0));
        }
    }

    /// An end tag closes an element.
    fn leave(&mut self) {
        if self.depth == 1 {
            self.in_data = false;
        }
    }

    /// Reads the part up to its end, or until the rows asked for are read.
    fn read<R: io::BufRead>(
        &mut self,
        reader: &mut XmlStreamReader<R>,
    ) -> Result<(), XmlStreamError> {
        let mut buf = Vec::new();
        loop {
            let more = match reader.read_event_into(&mut buf)? {
                Event::Start(start) => {
                    let more = self.enter(reader, &start, true);
                    self.depth += 1;
                    more
                }
                Event::Empty(start) => self.enter(reader, &start, false),
                Event::End(_) => {
                    self.depth = self.depth.saturating_sub(1);
                    self.leave();
                    true
                }
                Event::Eof => false,
                Event::Text(_)
                | Event::CData(_)
                | Event::Comment(_)
                | Event::Decl(_)
                | Event::PI(_)
                | Event::DocType(_)
                | Event::GeneralRef(_) => true,
            };
            if !more {
                return Ok(());
            }
        }
    }
}

impl SheetEdit {
    /// The `s` of each cell of `cells` that the part has: the `c` of the
    /// `sheetData` whose `r` (or, for a `c` with none, the cell after the one
    /// before it in the row) is in `cells`, with 0 for a `c` that has no `s`
    /// or whose `s` is not a number. A cell the part lacks is not in the
    /// result.
    ///
    /// The part is read again from `package`, which must be the package the
    /// edit was opened from, as a stream under the limits the edit was opened
    /// with: what the calls on this edit set (`set_cell`, `set_cell_style`, the
    /// cells a clear empties) is not reflected, so the formats are the part's
    /// own. Nothing is read when `cells` is empty, and reading stops at the
    /// first `row` after the last row of `cells`, so a part whose rows are
    /// out of order may have a cell in a later row that is not found.
    ///
    /// # Errors
    ///
    /// [`WriteError::PartMissing`] when `package` has no part of the edit's
    /// name. The part was read without a problem when the edit was opened, so
    /// a part that cannot be read now is not a diagnostic of the workbook but
    /// an error of the call: [`WriteError::Io`] when the zip cannot give the
    /// part (a method it does not support), or reading it fails, and
    /// [`WriteError::Invalid`] when its XML is not well formed or is past the
    /// limits, in the rows up to the last row of `cells`.
    pub fn part_cell_formats<R: Read + Seek>(
        &self,
        package: &mut Package<R>,
        cells: &BTreeSet<CellRef>,
    ) -> Result<BTreeMap<CellRef, u32>, WriteError> {
        let Some(last_row) = cells.iter().map(|cell| cell.row()).max() else {
            return Ok(BTreeMap::new());
        };
        let Presence::Part(index) = package.find(&self.part) else {
            return Err(WriteError::PartMissing {
                name: self.part.to_string(),
            });
        };
        // What the zip reader finds wrong with the part is not reported: the
        // edit's `open` reported it. The error does not name the part: it is an
        // `Io`, which a host quotes whole, and a workbook decides how long the
        // names of its parts are.
        let mut diagnostics = Diagnostics::new();
        let unreadable = || io::Error::other("a worksheet part cannot be read again");
        let entry = package.open_part(index, &mut diagnostics)?;
        let entry = entry.ok_or_else(unreadable)?;
        let mut reader = XmlStreamReader::new(BufReader::new(entry), &self.limits.xml);
        let mut scan = Scan {
            asked: cells,
            last_row,
            depth: 0,
            in_data: false,
            row: 0,
            column: 0,
            found: BTreeMap::new(),
        };
        scan.read(&mut reader)?;
        Ok(scan.found)
    }
}
