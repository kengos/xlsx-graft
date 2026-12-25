//! [`Row`]: one row of a sheet as [`SheetRows`](crate::SheetRows) reads
//! it, in a buffer the caller keeps and hands back for the next row.

use crate::{CellFormula, Value};

/// One row of a sheet: its number, the value of each column from A to the
/// last cell written in it, a column with no cell written being
/// [`Value::Empty`], and, when they are asked for, the formulas of its
/// cells ([`formulas`](Self::formulas)).
///
/// It is a buffer: [`SheetRows::next_row`](crate::SheetRows::next_row)
/// fills it in place of the row it held, so the values of a sheet's rows
/// are read into no more memory than the values of its longest row take.
/// The text of every string and error value of the row is one run of text
/// the values point into. The text of each formula is a `String` of its
/// own, freed when the next row is read into the buffer.
#[derive(Debug, Clone, Default)]
pub struct Row {
    number: u32,
    /// The text of the row's strings and error values, one after another.
    text: String,
    /// Each column's value, from A.
    cells: Vec<Slot>,
    /// The formulas of the row's cells, when they are asked for.
    formulas: Vec<CellFormula>,
}

/// One column's value, its text, if any, in [`Row::text`].
#[derive(Debug, Clone, Copy)]
pub(crate) enum Slot {
    /// A value with no text.
    Value(Value<'static>),
    /// A string: `text[start..end]`.
    String(usize, usize),
    /// An error value: `text[start..end]`.
    Error(usize, usize),
}

impl Row {
    /// An empty row, to read rows into.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The formulas of the row's cells, in the order of the cells, when
    /// [`SheetRows::with_formulas`](crate::SheetRows::with_formulas) asked
    /// for them: each cell of the row written with an `f` has one here, with
    /// or without a value. Empty when they are not asked for.
    #[must_use]
    pub fn formulas(&self) -> &[CellFormula] {
        &self.formulas
    }

    /// The row's number, from 1.
    #[must_use]
    pub fn number(&self) -> u32 {
        self.number
    }

    /// How many columns it has values for: up to its last cell written.
    #[must_use]
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Whether no cell of it is written.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// The value of the column at `index`, from 0 (A); `None` past its last
    /// cell written.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<Value<'_>> {
        self.cells.get(index).map(|slot| self.value(*slot))
    }

    /// The value of each column, from A to its last cell written.
    pub fn values(&self) -> impl Iterator<Item = Value<'_>> {
        self.cells.iter().map(|slot| self.value(*slot))
    }

    /// The value `slot` stands for.
    fn value(&self, slot: Slot) -> Value<'_> {
        let text = |start: usize, end: usize| self.text.get(start..end).unwrap_or_default();
        match slot {
            Slot::Value(value) => value,
            Slot::String(start, end) => Value::String(text(start, end)),
            Slot::Error(start, end) => Value::Error(text(start, end)),
        }
    }

    /// Empties the row to be row `number`.
    pub(crate) fn begin(&mut self, number: u32) {
        self.number = number;
        self.text.clear();
        self.cells.clear();
        self.formulas.clear();
    }

    /// The text the row's values point into, to add a cell's text to.
    pub(crate) fn text(&mut self) -> &mut String {
        &mut self.text
    }

    /// Adds the formula of a cell past the cells of those added.
    pub(crate) fn push_formula(&mut self, formula: CellFormula) {
        self.formulas.push(formula);
    }

    /// Sets the value of `column`, from 1, past the last column set: the
    /// columns between are empty.
    pub(crate) fn set(&mut self, column: u16, slot: Slot) {
        let before = usize::from(column).saturating_sub(1);
        self.cells.resize(before, Slot::Value(Value::Empty));
        self.cells.push(slot);
    }
}
