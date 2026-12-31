//! `SheetEdit::replace_rows`: the rows of the part's `sheetData` replaced by
//! rows a `RowsWriter` wrote, and the check that no call changes the rows
//! after that. `apply/rewriter.rs` writes them in place of the part's rows
//! and of its `dimension` (`dimension.rs`).

use super::SheetEdit;
use super::append;
use super::apply::Rw;
use super::pass::through;
use super::tag::{name_of, write_end};
use crate::SpooledRows;
use crate::error::WriteError;
use crate::sheet::SheetError;
use std::io::Write;
use xlsx_graft_xml::events::{BytesStart, Event};

impl SheetEdit {
    /// Replaces the rows of the part's `sheetData` by `rows` (what
    /// `RowsWriter::finish` returned): `apply` writes the `sheetData` start
    /// tag the part has, then the rows, then its end tag, in the one stream
    /// that writes the part, so the rows a `RowsWriter` made are neither
    /// inflated in memory as a whole nor combined with the rows of the part.
    /// The `row` and `c` elements of the part are read and not written:
    /// their content is not parsed into rows or cells and is not checked (the
    /// replacement is not refused for a `row` whose `r` is not a row number
    /// from 1 to 1,048,576), and nothing is held of them. An empty `sheetData` of the part keeps its
    /// start tag and gets the rows as its content, and a part with no
    /// `sheetData` gets a new one; rows with no row to write (no row with a
    /// cell or a height) leave an empty `sheetData`, and a part with none
    /// gets none.
    ///
    /// The `dimension` of the part is not widened but set: its `ref` becomes
    /// the range of the cells of `rows` ([`SpooledRows::cells`]), whatever
    /// `ref` the part had (`A1` for rows with no cell, a single cell as that
    /// cell, `B3`), and a part with no `dimension` gets none.
    ///
    /// What the replacement does not correct, which the caller handles in
    /// the same `PackageEdit`, as for [`set_cell`](Self::set_cell):
    ///
    /// - The formulas of the part's cells are removed together with the
    ///   part's rows. Formulas elsewhere that refer to the replaced cells
    ///   keep the values cached before the replacement, and `calcChain` is
    ///   not corrected: the caller sets `fullCalcOnLoad="1"` on the workbook's
    ///   `calcPr` and removes `calcChain`.
    /// - A chart that reads the sheet keeps the values cached in the chart
    ///   part (`c:numCache`, `c:strCache`); Excel reads the cells again when
    ///   it opens the workbook.
    /// - A table of the sheet whose header cell is not the text of its
    ///   `tableColumn`'s `name` is repaired by Excel: the caller reads
    ///   [`table_headers`](Self::table_headers) and refuses the rows
    ///   when one of them is not in the rows, which replace the header cells
    ///   too. The range of a table is not changed either: the caller gives it the
    ///   one of the rows with a [`TableEdit`](crate::table::TableEdit).
    /// - `sharedStrings` is neither read nor written: the strings the part's
    ///   cells used stay in the table as unused `si` and the `count` of the
    ///   `sst` is as it was.
    /// - A pivot table that reads the sheet: the caller gives the part of the
    ///   sheet to `PivotRefresh::apply`.
    ///
    /// The row heights of `rows` are in the rows (`Row::height`):
    /// [`set_row_height`](Self::set_row_height) is for the rows of the part
    /// and is refused after the replacement. The calls outside `sheetData`
    /// ([`merge`](Self::merge), [`unmerge`](Self::unmerge),
    /// [`set_column_width`](Self::set_column_width),
    /// [`freeze_panes`](Self::freeze_panes),
    /// [`set_auto_filter`](Self::set_auto_filter),
    /// [`remove_auto_filter`](Self::remove_auto_filter),
    /// [`protect`](Self::protect), [`unprotect`](Self::unprotect)) are accepted. A call is refused with
    /// [`SheetError::RowsReplaced`] before its arguments are checked.
    ///
    /// When a row of `rows` has a height (`Row::height`) and the part has no
    /// `sheetViews`, `apply` adds
    /// `<sheetViews><sheetView workbookViewId="0"/></sheetViews>` (see
    /// [`FrozenPanes::write_sheet_views`](crate::sheet::FrozenPanes::write_sheet_views)
    /// for why).
    ///
    /// A call that is refused changes nothing: `rows` is dropped, and a
    /// caller that wants to replace again makes the rows again.
    ///
    /// # Errors
    ///
    /// [`SheetError::RowsReplaced`] for a second call;
    /// [`SheetError::RowsEdited`] after a call that changed the rows of the
    /// part ([`set_cell`](Self::set_cell),
    /// [`set_cell_style`](Self::set_cell_style),
    /// [`set_row_height`](Self::set_row_height),
    /// [`append_rows`](Self::append_rows), also with rows that have no cell,
    /// and [`clear_merged_values`](Self::clear_merged_values)). Nothing
    /// changes.
    pub fn replace_rows(&mut self, rows: SpooledRows) -> Result<(), SheetError> {
        self.check_not_replaced()?;
        if !self.cells.is_empty() || !self.rows.is_empty() || self.appended.is_some() {
            return Err(SheetError::RowsEdited);
        }
        self.replaced = Some(rows);
        Ok(())
    }

    /// Refuses a call that changes the rows after `replace_rows`.
    ///
    /// # Errors
    ///
    /// [`SheetError::RowsReplaced`].
    pub(super) fn check_not_replaced(&self) -> Result<(), SheetError> {
        match self.replaced {
            Some(_) => Err(SheetError::RowsReplaced),
            None => Ok(()),
        }
    }
}

/// Writes the `sheetData` `start` (`opened`: it has an end tag) with the rows
/// `rows` in place of the rows it has: the content is read up to its end tag and not written,
/// and `start` is written as an empty element when `rows` has no row to write.
///
/// # Errors
///
/// The error of the reader or the writer, and that of reading `rows`.
pub(super) fn stream(
    rw: &mut Rw<'_>,
    prefix: &str,
    rows: &mut SpooledRows,
    (start, opened): (BytesStart<'static>, bool),
) -> Result<(), WriteError> {
    if opened {
        through(rw, 1, false)?;
    }
    if rows.rows().is_none() {
        return Ok(rw.write(Event::Empty(start))?);
    }
    let name = name_of(&start);
    rw.write(Event::Start(start))?;
    append::write_rows(rows, rw.output_mut(), prefix)?;
    write_end(rw, &name)
}

/// Writes a new `sheetData` of `rows`, for a part that has none; nothing when
/// `rows` has no row to write.
///
/// # Errors
///
/// The error of the writer, and that of reading `rows`.
pub(super) fn write_new(
    out: &mut dyn Write,
    prefix: &str,
    rows: &mut SpooledRows,
) -> Result<(), WriteError> {
    if rows.rows().is_none() {
        return Ok(());
    }
    write!(out, "<{prefix}sheetData>")?;
    append::write_rows(rows, out, prefix)?;
    Ok(write!(out, "</{prefix}sheetData>")?)
}
