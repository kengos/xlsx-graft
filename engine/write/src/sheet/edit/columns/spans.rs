//! [`SheetEdit::column_spans`]: how wide each column is shown: not at all when the
//! part hides it, then as the table of widths says, then the `cols` of the part,
//! then its `sheetFormatPr`. The part is read again, up to its `sheetData`, and
//! only for the caller that asks.

use super::ColumnOps;
use super::stream::columns_of;
use crate::error::WriteError;
use crate::scanned::{PartReader, scanned};
use crate::sheet::column_spans::{ColumnSpans, Run, base_pixels, pixels};
use crate::sheet::edit::SheetEdit;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::tag::{attribute, is_true};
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
    /// The first column of each of the `cols` that is hidden, in ascending order.
    hidden: Vec<u16>,
}

/// The pixels of the width that the attribute `key` of `start` gives, `None`
/// inside when it is none that Excel takes.
fn width(start: &BytesStart<'_>, key: &str) -> Option<Option<u32>> {
    let text = attribute(start, key)?;
    Some(text.trim().parse().ok().and_then(pixels))
}

/// The columns of `col` and whether they are hidden, and so have no pixels whatever
/// its `width`; `None` for a `col` that is not for columns in order, or that is not
/// hidden and whose `width` is none that Excel takes.
fn run(col: &BytesStart<'_>) -> Option<(Run, bool)> {
    let (first, last) = columns_of(col)?;
    if attribute(col, "hidden").is_some_and(|flag| is_true(&flag)) {
        return Some(((first, last, Some(0)), true));
    }
    let pixels = match width(col, "width") {
        Some(pixels) => Some(pixels?),
        None => None,
    };
    Some(((first, last, pixels), false))
}

/// The pixels of a column no `col` is for, as `format`, a `sheetFormatPr`, gives
/// them: its `defaultColWidth`, or what its `baseColWidth` makes.
fn default_of(format: &BytesStart<'_>) -> Option<u32> {
    let base = || attribute(format, "baseColWidth")?.trim().parse().ok();
    let width = width(format, "defaultColWidth").flatten();
    width.or_else(|| base().map(base_pixels))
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
                    given.default = given.default.or_else(|| default_of(&start));
                }
            }
            2 if in_cols && is("col") => {
                let after = given.cols.last().map_or(0, |(_, last, _)| *last);
                if let Some((run, is_hidden)) = run(&start).filter(|(run, _)| run.0 > after) {
                    given.hidden.extend(is_hidden.then_some(run.0));
                    given.cols.push(run);
                }
            }
            _ => {}
        }
        depth += usize::from(opened);
    }
}

impl ColumnOps {
    /// The columns of `given` with the widths of the table laid over them, but for
    /// those that are hidden: a width set leaves a `col` hidden.
    fn over(&self, given: Given) -> ColumnSpans {
        let Given {
            default,
            cols,
            hidden,
        } = given;
        let is_hidden = |first: u16| hidden.binary_search(&first).is_ok();
        let under = ColumnSpans::new(cols, default);
        let runs = under.iter().flat_map(|span| {
            // A span begins where the `col` it is of does.
            let is_hidden = is_hidden(span.first);
            let pieces = self.pieces(span.first, span.last).into_iter();
            pieces.map(move |piece| {
                let pixels = match piece.width {
                    _ if is_hidden => Some(0),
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
    /// How wide each column of the sheet is once the calls are applied: 0 for one
    /// that the `cols` of the part hide, whatever width a call gave it, then the
    /// width [`set_column_width`](Self::set_column_width) gave it, or that of the
    /// `cols`, or that of the `sheetFormatPr` of the part (its `defaultColWidth`, or
    /// what its `baseColWidth` makes), or 64 pixels. A `width` that Excel does
    /// not take is as if it were not there. `package` is the one the sheet was
    /// opened from.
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
