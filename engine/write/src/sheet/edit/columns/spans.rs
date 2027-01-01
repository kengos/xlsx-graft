//! [`SheetEdit::column_spans`]: how wide each column is shown: as the table of
//! widths says, then the `cols` of the part, then its `sheetFormatPr`. The part
//! is read again, up to its `sheetData`, and only for the caller that asks.

use super::ColumnOps;
use super::stream::columns_of;
use crate::error::WriteError;
use crate::scanned::{PartReader, scanned};
use crate::sheet::column_spans::{ColumnSpans, Run, pixels};
use crate::sheet::edit::SheetEdit;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::tag::attribute;
use std::io::{Read, Seek};
use xlsx_graft_package::{Package, Presence};
use xlsx_graft_xml::XmlStreamError;
use xlsx_graft_xml::events::{BytesStart, Event};

/// What the part says of the widths of its columns.
#[derive(Default)]
struct Given {
    /// The pixels of a column no `col` is for.
    default: Option<u32>,
    /// The `col`s in ascending order: one that does not start after those before
    /// it is left out.
    cols: Vec<Run>,
}

/// The pixels of the width that the attribute `key` of `start` gives, `None`
/// inside when it is none that Excel takes.
fn width(start: &BytesStart<'_>, key: &str) -> Option<Option<u32>> {
    let text = attribute(start, key)?;
    Some(text.trim().parse().ok().and_then(pixels))
}

/// The columns of `col`, hidden ones having no pixels; `None` for a `col` that is
/// not for columns in order, or whose `width` is none that Excel takes.
fn run(col: &BytesStart<'_>) -> Option<Run> {
    let (first, last) = columns_of(col)?;
    let pixels = match width(col, "width") {
        Some(pixels) => Some(pixels?),
        None => None,
    };
    let hidden = attribute(col, "hidden").is_some_and(|flag| flag == "1" || flag == "true");
    Some((first, last, if hidden { Some(0) } else { pixels }))
}

/// Reads the part up to its `sheetData`.
fn scan(reader: &mut PartReader<'_>) -> Result<Option<Given>, XmlStreamError> {
    let mut given = Given::default();
    let (mut depth, mut in_cols) = (0_usize, false);
    let mut buf = Vec::new();
    loop {
        let (start, opened) = match reader.read_event_into(&mut buf)? {
            Event::Start(start) => (start, true),
            Event::Empty(start) => (start, false),
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                continue;
            }
            Event::Eof => return Ok(Some(given)),
            _ => continue,
        };
        let name = reader.resolve_element(start.name());
        let is = |local| is_main(&name, local);
        match depth {
            1 if is("sheetData") => return Ok(Some(given)),
            1 => {
                in_cols = is("cols");
                if is("sheetFormatPr") {
                    let pixels = width(&start, "defaultColWidth").flatten();
                    given.default = given.default.or(pixels);
                }
            }
            2 if in_cols && is("col") => {
                let after = given.cols.last().map_or(0, |(_, last, _)| *last);
                given.cols.extend(run(&start).filter(|run| run.0 > after));
            }
            _ => {}
        }
        depth += usize::from(opened);
    }
}

impl ColumnOps {
    /// The columns of `given` with the widths of the table laid over them.
    fn over(&self, given: Given) -> ColumnSpans {
        let Given { default, cols } = given;
        let under = ColumnSpans::new(cols, default);
        let runs = under.iter().flat_map(|span| {
            let pieces = self.pieces(span.first, span.last).into_iter();
            pieces.map(move |piece| {
                let pixels = match piece.width {
                    Some(width) => width.and_then(pixels),
                    None => Some(span.pixels),
                };
                (piece.first, piece.last, pixels)
            })
        });
        ColumnSpans::new(runs, default)
    }
}

impl SheetEdit {
    /// How wide each column of the sheet is once the calls are applied: the
    /// width [`set_column_width`](Self::set_column_width) gave it, or that of the
    /// `cols` of the part (0 for a hidden column), or that of its
    /// `sheetFormatPr`, or 64 pixels. A `width` that Excel does not take is as if
    /// it were not there. `package` is the one the sheet was opened from.
    ///
    /// # Errors
    ///
    /// [`WriteError::Io`] when reading the package fails.
    pub fn column_spans<R: Read + Seek>(
        &self,
        package: &mut Package<R>,
    ) -> Result<ColumnSpans, WriteError> {
        let given = match package.find(&self.part) {
            Presence::Part(index) => scanned(package, index, &self.limits.xml, scan)?,
            Presence::Absent | Presence::Unknown => None,
        };
        Ok(self.columns.over(given.unwrap_or_default()))
    }
}
