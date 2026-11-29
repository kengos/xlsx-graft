//! Writes the cells of a `row` with the table of `CellOps` applied: the
//! `c` that has a value to write replaced, the `c` that has a format to write
//! given the new `s`, the `c` that a range cleared holds written as `<c r s/>`,
//! the cells the part lacks written in their place, and every other event as
//! it was. The cells to write whose columns are after the last `c` are
//! written before the row's `extLst`, or before its end tag when it has none.
//! The start tags of the `c`, `f` and `extLst` are read (`cells/formula.rs`
//! refuses a value or a clear for a cell a formula owns); a `c` whose value is
//! replaced or cleared also has its children read and discarded.

use super::{CellOp, CellOps, StyleOp};
use crate::error::WriteError;
use crate::sheet::edit::apply::Rw;
use crate::sheet::edit::name::is_main;
use crate::sheet::edit::pass::through;
use crate::sheet::edit::refuse::invalid_ref;
use crate::sheet::edit::tag::{attribute, retag};
use std::io::{self, Write};
use std::ops::Range;
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::events::{BytesStart, Event};

/// One past the last column: the end of a range of all the columns.
const END_COLUMN: u16 = CellRef::MAX_COLUMN + 1;

/// Where the walk of the cells is.
struct Walk {
    /// The column of the last `c` read.
    previous: u16,
    /// The greatest column read: the cells to write up to it were written.
    done: u16,
}

/// The cell of the `c` `cell` of the row `row`: its `r`, or the one after
/// the column `previous` when it has none.
///
/// # Errors
///
/// [`WriteError::Invalid`] for an `r` that is not a cell of the row, or no
/// `r` after the last column.
fn cell_ref(
    rw: &Rw<'_>,
    cell: &BytesStart<'_>,
    row: u32,
    previous: u16,
) -> Result<CellRef, WriteError> {
    let at = match attribute(cell, "r") {
        Some(text) => CellRef::parse(text.trim()).ok(),
        None => CellRef::new(previous.saturating_add(1), row),
    };
    at.filter(|at| at.row() == row)
        .ok_or_else(|| invalid_ref(rw.offset()))
}

/// Writes the cell `at` as `<c r="A1" s="n"/>`, with no `s` for `None` and 0.
fn write_blank(
    out: &mut dyn Write,
    prefix: &str,
    at: CellRef,
    style: Option<u32>,
) -> io::Result<()> {
    write!(out, r#"<{prefix}c r="{at}""#)?;
    if let Some(style) = style.filter(|&style| style != 0) {
        write!(out, r#" s="{style}""#)?;
    }
    out.write_all(b"/>")
}

/// The `s` of the `c` `cell` as an index, `None` when it has none or it is
/// not a number.
fn original_style(cell: &BytesStart<'_>) -> Option<u32> {
    attribute(cell, "s").and_then(|s| s.trim().parse().ok())
}

/// The `s` of a cell: `style` as an index, or the one `original` is.
fn index(style: StyleOp, original: Option<u32>) -> Option<u32> {
    match style {
        StyleOp::Keep => original,
        StyleOp::Set(style) => Some(style),
    }
}

impl CellOps {
    /// Writes the cells to write in `columns` of the row `row`, as the cells
    /// the part lacks.
    fn write_cells(
        &self,
        mut out: &mut dyn Write,
        prefix: &str,
        row: u32,
        columns: Range<u16>,
    ) -> io::Result<()> {
        let cells = self.ops.range((row, columns.start)..(row, columns.end));
        // Every key of the table is a cell of the sheet.
        let cells = cells.filter_map(|(&(_, column), op)| Some((CellRef::new(column, row)?, op)));
        for (at, op) in cells {
            match op {
                CellOp::Value(cell, style) => {
                    cell.write(&mut out, at, index(*style, None), prefix)?
                }
                CellOp::Blank(style) => write_blank(out, prefix, at, index(*style, None))?,
                CellOp::Style(style) => write_blank(out, prefix, at, Some(*style))?,
            }
        }
        Ok(())
    }

    /// Writes every cell to write in the row `row`, for a row the part
    /// lacks.
    pub(in crate::sheet::edit) fn write_row(
        &self,
        out: &mut dyn Write,
        prefix: &str,
        row: u32,
    ) -> io::Result<()> {
        self.write_cells(out, prefix, row, 1..END_COLUMN)
    }

    /// Whether the table has a cell to write in the row `row`.
    pub(in crate::sheet::edit) fn has_row(&self, row: u32) -> bool {
        self.ops.range((row, 0)..(row, END_COLUMN)).next().is_some()
    }

    /// Writes the children of the `row` whose start tag was just written, up
    /// to its end tag, with the cells of the table: the cells to write that
    /// come before a `c` are written before it, those after the last `c`
    /// before the row's `extLst` when it has one, or before the end tag when it
    /// has none. A `c` whose column is not after the greatest column
    /// read (the row's cells out of order, or twice) is written as it is.
    ///
    /// # Errors
    ///
    /// The error of the reader or the writer; [`WriteError::Invalid`] for a
    /// `c` whose `r` is not a cell of the row; [`WriteError::CellInFormula`]
    /// for a cell a formula owns that has a value to write or is cleared.
    pub(in crate::sheet::edit) fn stream_row(
        &self,
        rw: &mut Rw<'_>,
        prefix: &str,
        row: u32,
    ) -> Result<(), WriteError> {
        let mut walk = Walk {
            previous: 0,
            done: 0,
        };
        let mut buf = Vec::new();
        while let Some(event) = rw.next(&mut buf)? {
            match event {
                Event::Start(cell) if is_cell(rw, &cell) => {
                    self.cell(rw, prefix, row, (&cell, true), &mut walk)?;
                }
                Event::Empty(cell) if is_cell(rw, &cell) => {
                    self.cell(rw, prefix, row, (&cell, false), &mut walk)?;
                }
                Event::Start(ext) if is_ext_lst(rw, &ext) => {
                    self.before_ext_lst(rw, prefix, row, &mut walk)?;
                    rw.write(Event::Start(ext))?;
                    through(rw, 1, true)?;
                }
                Event::Empty(ext) if is_ext_lst(rw, &ext) => {
                    self.before_ext_lst(rw, prefix, row, &mut walk)?;
                    rw.write(Event::Empty(ext))?;
                }
                Event::Start(other) => {
                    rw.write(Event::Start(other))?;
                    through(rw, 1, true)?;
                }
                Event::End(end) => {
                    let rest = walk.done + 1..END_COLUMN;
                    self.write_cells(rw.output_mut(), prefix, row, rest)?;
                    rw.write(Event::End(end))?;
                    break;
                }
                other => rw.write(other)?,
            }
        }
        Ok(())
    }

    /// Writes the cells to write that are after the greatest column read,
    /// before the `extLst` of the row: `row` has its `c` before its `extLst`
    /// (ECMA-376-1:2016 §18.3.1.73). A `c` after the `extLst` (a part out of
    /// that order) is then not after the greatest column read, and is written
    /// as it is.
    fn before_ext_lst(
        &self,
        rw: &mut Rw<'_>,
        prefix: &str,
        row: u32,
        walk: &mut Walk,
    ) -> Result<(), WriteError> {
        let rest = walk.done + 1..END_COLUMN;
        self.write_cells(rw.output_mut(), prefix, row, rest)?;
        walk.done = CellRef::MAX_COLUMN;
        Ok(())
    }

    /// Writes the `c` `cell` (`opened`: it has an end tag) of the row `row`:
    /// after the cells to write that come before it, replaced or given its
    /// new `s` when the table has the cell, and cleared when a range cleared
    /// holds it and the table has no call for it.
    fn cell(
        &self,
        rw: &mut Rw<'_>,
        prefix: &str,
        row: u32,
        (cell, opened): (&BytesStart<'_>, bool),
        walk: &mut Walk,
    ) -> Result<(), WriteError> {
        let at = cell_ref(rw, cell, row, walk.previous)?;
        let column = at.column();
        walk.previous = column;
        if column <= walk.done {
            return self.keep(rw, at, (cell.borrow(), opened));
        }
        self.write_cells(rw.output_mut(), prefix, row, walk.done + 1..column)?;
        walk.done = column;
        match self.ops.get(&(row, column)) {
            Some(CellOp::Value(encoded, style)) => {
                let original = original_style(cell);
                self.children(rw, at, opened, false)?;
                encoded.write(rw.output_mut(), at, index(*style, original), prefix)?;
                Ok(())
            }
            Some(CellOp::Blank(style)) => self.blank(rw, prefix, at, (cell, opened), *style),
            Some(CellOp::Style(style)) => {
                let value = (*style != 0).then(|| style.to_string());
                self.keep(rw, at, (retag(cell, &[("s", value)]), opened))
            }
            None if self.clears(at) => self.blank(rw, prefix, at, (cell, opened), StyleOp::Keep),
            None => self.keep(rw, at, (cell.borrow(), opened)),
        }
    }

    /// Writes the `c` `cell` (`opened`: it has an end tag) of the cell `at`
    /// as `<c r s/>`, its value and formula read and discarded, with the `s`
    /// `style` gives.
    fn blank(
        &self,
        rw: &mut Rw<'_>,
        prefix: &str,
        at: CellRef,
        (cell, opened): (&BytesStart<'_>, bool),
        style: StyleOp,
    ) -> Result<(), WriteError> {
        let original = original_style(cell);
        self.children(rw, at, opened, false)?;
        write_blank(rw.output_mut(), prefix, at, index(style, original))?;
        Ok(())
    }

    /// Writes the `c` `start` and its children as they are, checking the
    /// formula of the cell `at`.
    fn keep(
        &self,
        rw: &mut Rw<'_>,
        at: CellRef,
        (start, opened): (BytesStart<'_>, bool),
    ) -> Result<(), WriteError> {
        if opened {
            rw.write(Event::Start(start))?;
            self.children(rw, at, true, true)
        } else {
            Ok(rw.write(Event::Empty(start))?)
        }
    }
}

/// Whether `cell` is a `c` of the main namespace.
fn is_cell(rw: &Rw<'_>, cell: &BytesStart<'_>) -> bool {
    is_main(&rw.resolve_element(cell.name()), "c")
}

/// Whether `ext` is an `extLst` of the main namespace.
fn is_ext_lst(rw: &Rw<'_>, ext: &BytesStart<'_>) -> bool {
    is_main(&rw.resolve_element(ext.name()), "extLst")
}
