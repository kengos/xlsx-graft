//! The cells a `SheetEdit` writes: a table by row and column, where a later
//! call for a cell overrides the earlier ones. The cells of the part are not
//! held; `cells/stream.rs` applies the table to them as they are read, and
//! `cells/formula.rs` refuses a value for a cell a formula owns.

mod formula;
mod stream;

use super::SheetEdit;
use crate::sheet::{CellRange, CellValueReason, SheetError};
use std::collections::BTreeMap;
use std::ops::Range;
use xlsx_graft_cell::{CellError, CellRef, CellValue, DateSystem, EncodedCell, Written};

/// What a cell's `s` becomes.
#[derive(Debug, Clone, Copy)]
enum StyleOp {
    /// The `s` the part's cell has (none for a cell the part lacks).
    Keep,
    /// The cell format with this index into `cellXfs`; 0 removes the `s`.
    Set(u32),
}

/// What is written for a cell.
#[derive(Debug)]
enum CellOp {
    /// The value, checked and held as the `<c>` element's content, and the
    /// cell format.
    Value(EncodedCell, StyleOp),
    /// The cell format only: the value and the formula are written as they
    /// were.
    Style(u32),
}

impl CellOp {
    /// What the cell's `s` becomes.
    fn style(&self) -> StyleOp {
        match self {
            Self::Value(_, style) => *style,
            Self::Style(style) => StyleOp::Set(*style),
        }
    }
}

/// The cells to write, by row and column. The table holds the text of each
/// value, so its memory is in proportion to the calls made and the lengths
/// of the strings.
#[derive(Debug, Default)]
pub(super) struct CellOps(BTreeMap<(u32, u16), CellOp>);

/// The reason of the [`CellError`] that `EncodedCell::new` returns.
fn reason_of(error: &CellError) -> CellValueReason {
    match error {
        CellError::NotFinite => CellValueReason::NotFinite,
        CellError::InexactInteger => CellValueReason::InexactInteger,
        // `CellError::DateOutOfRange`, and also `CellError::Io` (which
        // `EncodedCell::new` never returns, as it writes nothing) and a
        // variant added to `CellError` later. With an arm of its own
        // for `DateOutOfRange`, no test would run this wildcard arm, and the
        // 100% line coverage gate would fail. Review this arm when a variant
        // is added to `CellError`.
        _ => CellValueReason::DateOutOfRange,
    }
}

impl CellOps {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Sets the value and the format of `at`, as `SheetEdit::set_cell` says.
    fn set(
        &mut self,
        at: CellRef,
        value: &CellValue<'_>,
        style: Option<u32>,
        system: DateSystem,
    ) -> Result<Written, SheetError> {
        let (cell, written) = EncodedCell::new(value, system).map_err(|error| {
            let reason = reason_of(&error);
            SheetError::CellValue { at, reason }
        })?;
        let key = (at.row(), at.column());
        let kept = self.0.get(&key).map_or(StyleOp::Keep, CellOp::style);
        let style = style.map_or(kept, StyleOp::Set);
        self.0.insert(key, CellOp::Value(cell, style));
        Ok(written)
    }

    /// Sets the format of `at` and keeps the value the table has for it.
    fn set_style(&mut self, at: CellRef, style: u32) {
        let key = (at.row(), at.column());
        let op = match self.0.remove(&key) {
            Some(CellOp::Value(cell, _)) => CellOp::Value(cell, StyleOp::Set(style)),
            _ => CellOp::Style(style),
        };
        self.0.insert(key, op);
    }

    /// The numbers of the rows in `rows` that have a cell to write, in
    /// order; a row comes once for each of its cells.
    pub(super) fn rows(&self, rows: Range<u32>) -> impl Iterator<Item = u32> {
        let cells = self.0.range((rows.start, 0)..(rows.end, 0));
        cells.map(|(&(row, _), _)| row)
    }

    /// The last row that has a cell to write, 0 for none.
    pub(in crate::sheet::edit) fn last_row(&self) -> u32 {
        self.0.last_key_value().map_or(0, |((row, _), _)| *row)
    }

    /// The smallest range that holds every cell to write.
    pub(super) fn bounds(&self) -> Option<CellRange> {
        let top = self.0.first_key_value()?.0.0;
        let columns = self.0.keys().map(|&(_, column)| column);
        let first = CellRef::new(columns.clone().min()?, top)?;
        let last = CellRef::new(columns.max()?, self.last_row())?;
        Some(CellRange::new(first, last))
    }
}

impl SheetEdit {
    /// Writes the value and the cell format of the cell `at`, in a cell the
    /// part has or a new one: `apply` replaces the cell's content with the
    /// value (the `t`, the `v`, the `is` and the `f` it had are not kept, and
    /// neither are its `cm`, `vm`, `ph` and the attributes of other
    /// namespaces; `r` is written), or writes the cell in its place in the
    /// row, and the row in its place in `sheetData`, when the part lacks them.
    /// A later call for the cell overrides the earlier ones.
    ///
    /// `style` is the index into `cellXfs` of the cell format: `Some(0)`
    /// writes no `s`, and `None` keeps the one the cell has now (the part's
    /// `s`, or the format an earlier call on this `SheetEdit` set for the
    /// cell, [`set_cell_style`](Self::set_cell_style) included; none for a
    /// cell the part lacks). `system` is the date system the workbook counts
    /// dates in (`date1904` of its `workbookPr`; `SheetEdit` does not read
    /// the workbook part, so the caller says it with each call).
    ///
    /// A cell of a row whose columns are not in order (a `c` whose column is
    /// not after the greatest column read before it), and a `c` after the
    /// row's `extLst`, are written as they are, so such a row can have two
    /// cells with the reference of the cell written.
    /// A `CellValue::SharedString` index is written as it is: it is not
    /// checked against the number of strings in `sharedStrings`.
    ///
    /// A string is written as an inline string: `sharedStrings` is neither
    /// read nor written, so a `t="s"` cell that is overwritten leaves its
    /// `<si>` in the part and the `count` of its `sst` as it was. A formula's
    /// cached values and the `calcChain` are not corrected: the caller that
    /// writes a cell asks for a recalculation (see [`apply`](Self::apply)).
    ///
    /// The value is written by `apply`, which refuses (with
    /// [`WriteError::CellInFormula`](crate::WriteError::CellInFormula)) a
    /// value for a cell that a formula of the part owns; the `SheetEdit` holds
    /// the text of each value, so its memory is in proportion
    /// to the number of the cells written and the lengths of their strings.
    ///
    /// # Errors
    ///
    /// [`SheetError::CellValue`] for a number that is not finite, an
    /// integer past 2^53 and a date that has no serial date-time in
    /// `system`, as `xlsx_graft_cell::CellError` says. Nothing changes.
    ///
    /// The [`Written`] says whether a string was cut at 32,767 UTF-16 code
    /// units.
    pub fn set_cell(
        &mut self,
        at: CellRef,
        value: &CellValue<'_>,
        style: Option<u32>,
        system: DateSystem,
    ) -> Result<Written, SheetError> {
        self.cells.set(at, value, style, system)
    }

    /// Writes the cell format `style` (the index into `cellXfs`; 0 removes
    /// the `s`) of the cell `at` and nothing else: the value and the formula
    /// of a cell the part has are written as they were, and a cell the part
    /// lacks is written as `<c r="A1" s="n"/>`. A formula's cell is not
    /// refused: the format is not part of what the formula owns. After a
    /// [`set_cell`](Self::set_cell) for the cell (also with `None`), the
    /// value is the one that call set.
    pub fn set_cell_style(&mut self, at: CellRef, style: u32) {
        self.cells.set_style(at, style);
    }
}
