//! `SheetEdit::open`: the worksheet part read once as a stream, for the
//! `mergeCell`s of each `mergeCells`, whether the first `sheetView` of
//! `workbookViewId` 0 has a `pane`, whether the part has a `sheetViews` at
//! any depth, whether there is a `sheetProtection` and an
//! `autoFilter`, how many `tablePart`s it has, the `ref` of each
//! `hyperlink` and the relationship its `r:id` names, the relationship of the
//! `legacyDrawing`, the kinds of child that an
//! `mc:AlternateContent` veils, and the greatest row number of the `sheetData`'s rows.

use super::auto_filter::FilterEdit;
use super::cells::CellOps;
use super::hyperlinks::HyperlinksEdit;
use super::legacy_drawing::LegacyDrawingEdit;
use super::merges::{Entry, Merges};
use super::name::{child_kind, is_main};
use super::panes::PaneEdit;
use super::protection::ProtectionEdit;
use super::relationship_numbers::{RelationshipNumbers, Via};
use super::table_parts::TablePartsEdit;
use super::tables;
use super::tag::attribute;
use super::wrapped::{WrappedChildren, reach};
use super::{SheetEdit, columns::ColumnOps, rows::RowOps};
use crate::WriteLimits;
use crate::error::WriteError;
use crate::sheet::{CellRange, RowHeight, WorksheetChild};
use std::collections::BTreeSet;
use std::io::{BufReader, Read, Seek};
use xlsx_graft_diagnostics::{Diagnostic, Diagnostics, Echo, Location, SchemaReason};
use xlsx_graft_package::{Package, Part, PartName, Presence};
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlStreamError, XmlStreamReader};

/// Which child of the root the scan is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Hyperlinks,
    MergeCells,
    SheetData,
    SheetViews,
    TableParts,
}

/// What the scan reads of the part.
#[derive(Default)]
struct Scan {
    /// The elements open: 0 outside the root.
    depth: usize,
    section: Option<Section>,
    /// Whether the first `sheetView` of `workbookViewId` 0 is being read.
    in_view: bool,
    view_seen: bool,
    has_pane: bool,
    /// Whether the part has a `sheetViews` element of the main namespace at
    /// any depth inside the root. The worksheet schema has `sheetViews` only
    /// as a child of the root (ECMA-376-1:2016 §18.3.1.99), so one inside an
    /// `mc:Choice` or `mc:Fallback` of an `mc:AlternateContent` is still the
    /// sheet's views, wherever it is in the part. One that is only in an
    /// `mc:Choice` (none in the `mc:Fallback`) counts as present too.
    has_views: bool,
    has_protection: bool,
    /// Whether the root has an `autoFilter` child, and the `ref` of the first.
    has_filter: bool,
    filter_range: Option<CellRange>,
    /// The kinds of child of which the facts above and below, read at the root,
    /// are not all the part holds.
    wrapped: WrappedChildren<WorksheetChild>,
    /// How many `cols` the part has.
    cols: usize,
    merges: Vec<Entry>,
    /// The `ref` of each `hyperlink`, and what its `r:id` names.
    hyperlinks: Vec<(Option<CellRange>, Via)>,
    /// The relationships to what is outside the package, of the type of a link,
    /// that an element other than a `hyperlink` names, by their numbers; an
    /// attribute of a `hyperlink` other than its `r:id` is not looked at.
    named_elsewhere: BTreeSet<u32>,
    /// What the `legacyDrawing` names, when the root has one.
    legacy_drawing: Option<Via>,
    /// How many `tablePart`s the `tableParts` children of the root have.
    table_parts: usize,
    /// The number of the last `row` read, 0 before the first.
    previous_row: u32,
    /// The greatest number of the rows read.
    last_row: u32,
}

impl Scan {
    /// The element `start` starts at the current depth; `opened` is whether
    /// it has an end tag, and `numbers` the relationships of the sheet.
    fn enter<R: std::io::BufRead>(
        &mut self,
        reader: &XmlStreamReader<R>,
        (start, opened): (&BytesStart<'_>, bool),
        numbers: &RelationshipNumbers,
    ) -> Result<(), XmlStreamError> {
        let name = reader.resolve_element(start.name());
        let is = |local| is_main(&name, local);
        self.has_views |= self.depth >= 1 && is("sheetViews");
        self.wrapped.enter(
            &name,
            child_kind(&name).map(|kind| (kind, reach(kind))),
            (self.depth, opened),
            reader.offset(),
        );
        let in_links = self.depth == 2 && self.section == Some(Section::Hyperlinks);
        if in_links && is("hyperlink") {
            (self.hyperlinks).push((range_of(start), numbers.via(reader, start)));
        } else {
            numbers.note(reader, start, &mut self.named_elsewhere);
        }
        match self.depth {
            0 if !is("worksheet") => return Err(not_a_worksheet(reader, start)),
            1 if is("mergeCells") => {
                self.section = opened.then_some(Section::MergeCells);
            }
            1 if is("hyperlinks") => self.section = opened.then_some(Section::Hyperlinks),
            1 if is("sheetViews") => self.section = opened.then_some(Section::SheetViews),
            1 if is("sheetData") => self.section = opened.then_some(Section::SheetData),
            1 if is("tableParts") => self.section = opened.then_some(Section::TableParts),
            1 if is("sheetProtection") => self.has_protection = true,
            1 if is("autoFilter") && !self.has_filter => {
                self.has_filter = true;
                self.filter_range = range_of(start);
            }
            1 if is("legacyDrawing") => {
                let first = self.legacy_drawing.is_none();
                let via = first.then(|| numbers.via(reader, start));
                self.legacy_drawing = Some(via.unwrap_or(Via::Unknown));
            }
            1 if is("cols") => self.cols += 1,
            2 if self.section == Some(Section::MergeCells) && is("mergeCell") => {
                self.merges.push(Entry::new(range_of(start)));
            }
            2 if self.section == Some(Section::TableParts) && is("tablePart") => {
                self.table_parts += 1;
            }
            2 if self.section == Some(Section::SheetData) && is("row") => self.row(start),
            2 if self.section == Some(Section::SheetViews) && is("sheetView") => {
                let id = attribute(start, "workbookViewId");
                let first =
                    !self.view_seen && id.is_some_and(|id| id.trim().parse::<u32>() == Ok(0));
                self.view_seen |= first;
                self.in_view = first && opened;
            }
            3 if self.in_view && is("pane") => self.has_pane = true,
            _ => {}
        }
        Ok(())
    }

    /// Counts the `row` `start` of the `sheetData`: its `r`, or the number
    /// after the row before it when that is not a number (as `apply` reads
    /// it, which refuses an `r` that is not a row of the sheet; such a row is
    /// not counted).
    fn row(&mut self, start: &BytesStart<'_>) {
        let number = attribute(start, "r").and_then(|text| text.trim().parse::<u32>().ok());
        let number = number.or(self.previous_row.checked_add(1));
        if let Some(number) = number.filter(|&number| RowHeight::new(number, 0.0).is_ok()) {
            self.previous_row = number;
            self.last_row = self.last_row.max(number);
        }
    }

    /// An end tag closes an element.
    fn leave(&mut self) {
        match self.depth {
            1 => self.section = None,
            2 => self.in_view = false,
            _ => {}
        }
    }
}

/// The `ref` of `start`, `None` when it is left out or is not a range.
fn range_of(start: &BytesStart<'_>) -> Option<CellRange> {
    attribute(start, "ref").and_then(|text| CellRange::parse(text.trim()).ok())
}

/// `xml_schema_invalid` for a root that is not a `worksheet` of the main
/// namespace.
fn not_a_worksheet<R: std::io::BufRead>(
    reader: &XmlStreamReader<R>,
    root: &BytesStart<'_>,
) -> XmlStreamError {
    let name = reader.resolve_element(root.name()).1;
    XmlStreamError::Invalid(Diagnostic::XmlSchemaInvalid {
        offset: reader.offset(),
        reason: SchemaReason::UnexpectedElement,
        name: Echo::new(name.as_ref()),
    })
}

/// Reads the part to its end; `numbers` is the relationships of the sheet.
fn scan<R: std::io::BufRead>(
    reader: &mut XmlStreamReader<R>,
    numbers: &RelationshipNumbers,
) -> Result<Scan, XmlStreamError> {
    let mut scan = Scan::default();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(start) => {
                scan.enter(reader, (&start, true), numbers)?;
                scan.depth += 1;
            }
            Event::Empty(start) => scan.enter(reader, (&start, false), numbers)?,
            Event::End(_) => {
                scan.depth = scan.depth.saturating_sub(1);
                scan.leave();
            }
            Event::Eof => return Ok(scan),
            _ => {}
        }
    }
}

impl SheetEdit {
    /// Reads the worksheet `part` of `package`, as `SheetEdit::open` says.
    pub(super) fn read<R: Read + Seek>(
        package: &mut Package<R>,
        part: &PartName,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<Option<Self>, WriteError> {
        if part.is_relationships() {
            return Err(WriteError::PartReserved {
                name: part.to_string(),
            });
        }
        let Presence::Part(index) = package.find(part) else {
            return Err(WriteError::PartMissing {
                name: part.to_string(),
            });
        };
        let relationships = (package.parts().get(index)).map_or(&[][..], Part::relationships);
        let numbers = RelationshipNumbers::new(relationships);
        let (scanned, stopped) = {
            let Some(entry) = package.open_part(index, diagnostics)? else {
                return Ok(None);
            };
            let mut reader = XmlStreamReader::new(BufReader::new(entry), &limits.xml);
            let scanned = scan(&mut reader, &numbers);
            (scanned, reader.get_ref().get_ref().is_stopped())
        };
        let scan = match scanned {
            Ok(scan) => scan,
            Err(XmlStreamError::Invalid(diagnostic)) => {
                diagnostics.push(diagnostic, Location::default().with_part(part.as_str()));
                return Ok(None);
            }
            // A failure of the zip reader that refused the entry has its
            // diagnostic already; any other is one of the host.
            Err(error) => return if stopped { Ok(None) } else { Err(error.into()) },
        };
        let hyperlinks = HyperlinksEdit::new(scan.hyperlinks, scan.named_elsewhere);
        let Some(tables) = tables::read(package, index, &limits.xml, diagnostics)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            part: part.clone(),
            limits: *limits,
            merges: Merges::new(
                scan.merges,
                tables.ranged.iter().map(|table| table.range).collect(),
            ),
            columns: ColumnOps::new(scan.cols),
            rows: RowOps::default(),
            cells: CellOps::new(part.clone()),
            panes: PaneEdit::new(scan.has_pane, scan.has_views),
            filter: FilterEdit::new((scan.has_filter, scan.filter_range), &scan.wrapped),
            protection: ProtectionEdit::new(scan.has_protection),
            hyperlinks,
            legacy_drawing: LegacyDrawingEdit::new(scan.legacy_drawing),
            table_parts: TablePartsEdit::new(scan.table_parts),
            wrapped: scan.wrapped,
            appended: None,
            replaced: None,
            headers: tables::headers(&tables.ranged),
            tables: tables.ranged,
            all_tables_ranged: tables.all_ranged,
            part_last_row: scan.last_row,
        }))
    }
}
