//! Writes the `sheetData` of the part with the `row`s that have a height or a
//! cell in the tables: the height of a row that is there set or removed, a
//! row that is not there written in its place, and the cells of the rows
//! written by `cells/stream.rs`, and the rows appended after the last of them.
//! The start tags of the `row`s are read; the cells are read only in the rows
//! up to the last one that has a cell to write or is the last row of a range
//! cleared (for the formulas that own cells), and are written as they were
//! but for the cells the tables change.

use super::{END_ROW, RowOps};
use crate::SpooledRows;
use crate::error::WriteError;
use crate::sheet::RowHeight;
use crate::sheet::edit::append;
use crate::sheet::edit::apply::Rw;
use crate::sheet::edit::cells::CellOps;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::pass::through;
use crate::sheet::edit::refuse::invalid_ref;
use crate::sheet::edit::tag::{attribute, name_of, retag, write_end};
use std::ops::Range;
use xlsx_graft_xml::events::{BytesStart, Event};

/// Where the walk of the rows is.
struct Walk {
    /// The row number of the last `row` read.
    previous: u32,
    /// The greatest row number read: the rows that have a height or a cell
    /// to write, up to it, were written.
    done: u32,
}

/// The row number of `row`: its `r`, or the one after `previous` when it has
/// none.
///
/// # Errors
///
/// [`WriteError::Invalid`] for an `r` that is not a row of the sheet.
fn number(rw: &Rw<'_>, row: &BytesStart<'_>, previous: u32) -> Result<u32, WriteError> {
    let number = match attribute(row, "r") {
        Some(text) => text.trim().parse::<u32>().ok(),
        None => previous.checked_add(1),
    };
    number
        .filter(|&number| RowHeight::new(number, 0.0).is_ok())
        .ok_or_else(|| invalid_ref(rw.offset()))
}

impl RowOps {
    /// Writes a `row` for each height or cell to set whose row is in `rows`.
    fn insert(
        &self,
        rw: &mut Rw<'_>,
        prefix: &str,
        cells: &CellOps,
        rows: Range<u32>,
    ) -> Result<(), WriteError> {
        Ok(self.write_rows(rw.output_mut(), prefix, cells, rows)?)
    }

    /// Writes the `row` `row` (`opened`: it has an end tag), after the rows
    /// with a height or a cell that come before it, with its height set or
    /// removed when the table has one for its row, and its cells as
    /// `cells/stream.rs` writes them. A row whose number was already read is
    /// written as it is.
    fn row(
        &self,
        rw: &mut Rw<'_>,
        (prefix, cells): (&str, &CellOps),
        (row, opened): (&BytesStart<'_>, bool),
        walk: &mut Walk,
    ) -> Result<(), WriteError> {
        let at = number(rw, row, walk.previous)?;
        walk.previous = at;
        let fresh = at > walk.done;
        let touched = fresh && cells.has_row(at);
        let mut changes = Vec::new();
        if fresh {
            self.insert(rw, prefix, cells, walk.done + 1..at)?;
            walk.done = at;
            let height = self.0.get(&at).map(|height| match height {
                Some(height) => height.attributes().map(|(key, value)| (key, Some(value))),
                None => [("ht", None), ("customHeight", None)],
            });
            changes.extend(height.into_iter().flatten());
        }
        // The cells of a row with a cell written may fall outside the columns
        // that `spans` gives.
        if touched {
            changes.push(("spans", None));
        }
        let tag = if changes.is_empty() {
            row.borrow()
        } else {
            retag(row, &changes)
        };
        match (opened, touched) {
            (true, _) => {
                rw.write(Event::Start(tag))?;
                if fresh && at <= cells.last_row() {
                    cells.stream_row(rw, prefix, at)
                } else {
                    through(rw, 1, true)
                }
            }
            (false, true) => {
                let name = name_of(row);
                rw.write(Event::Start(tag))?;
                cells.write_row(rw.output_mut(), prefix, at)?;
                write_end(rw, &name)
            }
            (false, false) => Ok(rw.write(Event::Empty(tag))?),
        }
    }

    /// Writes the `sheetData` `start` (`opened`: it has an end tag) with the
    /// heights of the table and the cells of `cells`, then the rows
    /// `appended` before its end tag (or in it, when it is empty).
    ///
    /// # Errors
    ///
    /// The error of the reader or the writer; [`WriteError::Invalid`] for a
    /// `row` whose `r` is not a row of the sheet and for a `c` whose `r` is not
    /// a cell of its row; [`WriteError::CellInFormula`] for a cell a formula
    /// owns that has a value to write.
    pub(in crate::sheet::edit) fn stream(
        &self,
        rw: &mut Rw<'_>,
        prefix: &str,
        (cells, mut appended): (&CellOps, Option<&mut SpooledRows>),
        (start, opened): (BytesStart<'static>, bool),
    ) -> Result<(), WriteError> {
        if !opened {
            if self.adds_nothing(cells, appended.is_some()) {
                return Ok(rw.write(Event::Empty(start))?);
            }
            let name = name_of(&start);
            rw.write(Event::Start(start))?;
            self.insert(rw, prefix, cells, 1..END_ROW)?;
            if let Some(rows) = appended {
                append::write_rows(rows, rw.output_mut(), prefix)?;
            }
            return write_end(rw, &name);
        }
        rw.write(Event::Start(start))?;
        let mut walk = Walk {
            previous: 0,
            done: 0,
        };
        let mut buf = Vec::new();
        while let Some(event) = rw.next(&mut buf)? {
            match event {
                Event::Start(row) if is_row(rw, &row) => {
                    self.row(rw, (prefix, cells), (&row, true), &mut walk)?;
                }
                Event::Empty(row) if is_row(rw, &row) => {
                    self.row(rw, (prefix, cells), (&row, false), &mut walk)?;
                }
                Event::Start(other) => {
                    rw.write(Event::Start(other))?;
                    through(rw, 1, true)?;
                }
                Event::End(end) => {
                    self.insert(rw, prefix, cells, walk.done + 1..END_ROW)?;
                    if let Some(rows) = appended.take() {
                        append::write_rows(rows, rw.output_mut(), prefix)?;
                    }
                    rw.write(Event::End(end))?;
                    break;
                }
                other => rw.write(other)?,
            }
        }
        Ok(())
    }
}

/// Whether `row` is a `row` of the main namespace.
fn is_row(rw: &Rw<'_>, row: &BytesStart<'_>) -> bool {
    is_main(&rw.resolve_element(row.name()), "row")
}
