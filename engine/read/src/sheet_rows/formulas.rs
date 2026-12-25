//! [`CellFormula`]: the formula of a cell as the sheet's part writes it
//! (`f`, ECMA-376-1:2016 §18.3.1.40), and [`Formulas`], which gathers it
//! from the `f` element while the walk passes over that element, when
//! [`SheetRows::with_formulas`] asks for it.
//!
//! An `f` stays a skipped element to the walk: its attributes and what it
//! holds are not held to the schema, so asking for formulas adds no
//! diagnostic and changes none.

use super::SheetRows;
use crate::formula_text::FormulaBuffer;
use crate::schema::is_space;
use crate::{CellRange, CellRef, FormulaText, Row};
use xlsx_graft_diagnostics::Limit;
use xlsx_graft_xml::XmlVersion;
use xlsx_graft_xml::events::BytesStart;

/// The formula of a cell, as the part writes it: nothing about its text is
/// checked, and a cell of a shared formula is not given the text written in
/// another cell of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellFormula {
    /// The cell the `f` is written in.
    pub cell: CellRef,
    /// Its `t`: [`FormulaKind::Normal`] when it has none, as the schema's
    /// default is, and [`FormulaKind::Unknown`] when the value is not one of
    /// ST_CellFormulaType, letter case and white space included.
    pub kind: FormulaKind,
    /// Its text, its `_xHHHH_` escapes undone, empty when the element holds
    /// none. [`FormulaText::TooLong`] when it is longer than
    /// `maxFormulaBytes`, or than what the formulas before it in the row
    /// leave of `maxRowBytes`. Its length is counted in UTF-8 bytes once the
    /// XML references are resolved and before its `_xHHHH_` escapes are
    /// undone, and the formulas before it count with their escapes undone,
    /// so with 3 bytes left `_x0041_`, 1 byte once undone, is too long.
    /// `None` when the element holds an element of a
    /// namespace that `mc:Ignorable` does not name outside the `f`, so its
    /// text may not be the whole formula; the elements of a namespace it
    /// names are passed over, the text around them joined. A namespace the
    /// reader reads itself (SpreadsheetML's, that of `r:id`, XML's own) is
    /// not ignorable even when `mc:Ignorable` names it, so an element of one
    /// leaves `None`. The `mc:Ignorable` of the `f` itself is not read.
    pub text: Option<FormulaText>,
    /// Its `ref`; `None` when it has none or the value is not a range of
    /// cells, whatever its `kind`.
    pub range: Option<CellRange>,
    /// Its `si`; `None` when it has none or the value is not an
    /// `unsignedInt`, whatever its `kind`.
    pub shared_index: Option<u32>,
}

/// The type of a formula, its `t` (ST_CellFormulaType, ECMA-376-1:2016
/// §18.18.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormulaKind {
    /// `normal`.
    Normal,
    /// `shared`.
    Shared,
    /// `array`.
    Array,
    /// `dataTable`.
    DataTable,
    /// A `t` that is none of the four: what the text is a formula of is not
    /// known, so it is not to be taken as the cell's formula.
    Unknown,
}

impl FormulaKind {
    /// The kind the `t` `value` says. `None` stands for a value that cannot
    /// be decoded; the XML reader refuses a part that has one, so `None` is
    /// never passed for a part that reads.
    fn of(value: Option<&str>) -> Self {
        match value {
            Some("normal") => Self::Normal,
            Some("shared") => Self::Shared,
            Some("array") => Self::Array,
            Some("dataTable") => Self::DataTable,
            _ => Self::Unknown,
        }
    }
}

/// The formulas being gathered into the row being read.
#[derive(Debug, Default)]
pub(super) struct Formulas {
    /// `maxFormulaBytes`; `None` when formulas are not asked for, and then
    /// none is gathered.
    max: Option<Limit>,
    /// The formula of the `f` the walk is in.
    open: Option<Open>,
    /// The bytes of text the formulas of the row hold.
    held: u64,
}

/// A formula whose `f` has not ended.
#[derive(Debug)]
struct Open {
    /// What its start tag says, its text not set.
    formula: CellFormula,
    /// Its text; `None` once an element that is not ignorable is inside.
    text: Option<FormulaBuffer>,
}

impl Formulas {
    /// Starts a row, which holds no formula text yet.
    pub(super) fn row(&mut self) {
        self.held = 0;
    }

    /// Starts the formula of the `f` that starts with `start`, in `cell`,
    /// its text held to `maxFormulaBytes` and to what the row has left of
    /// `max_row_bytes`.
    pub(super) fn begin(
        &mut self,
        start: &BytesStart<'_>,
        cell: Option<CellRef>,
        max_row_bytes: Limit,
    ) {
        let (Some(max), Some(cell)) = (self.max, cell) else {
            return;
        };
        let left = max_row_bytes.value.saturating_sub(self.held);
        let room = usize::try_from(max.value.min(left)).unwrap_or(usize::MAX);
        self.open = Some(Open {
            formula: read(start, cell),
            text: Some(FormulaBuffer::new(room)),
        });
    }

    /// Looks at an element right inside the `f`: unless `ignorable` says it
    /// is passed over, the formula keeps no text. `ignorable` is asked only
    /// while a formula is being gathered.
    pub(super) fn element(&mut self, ignorable: impl FnOnce() -> bool) {
        if let Some(open) = &mut self.open
            && !ignorable()
        {
            open.text = None;
        }
    }

    /// Adds `piece`, text right inside the `f`.
    pub(super) fn text(&mut self, piece: &str) {
        if let Some(Open {
            text: Some(text), ..
        }) = &mut self.open
        {
            text.push(piece);
        }
    }

    /// Ends the `f`, putting its formula in `row`.
    pub(super) fn end(&mut self, row: &mut Row) {
        let Some(Open { formula, text }) = self.open.take() else {
            return;
        };
        let text = text.map(FormulaBuffer::finish);
        if let Some(FormulaText::Whole(whole)) = &text {
            self.held = self.held.saturating_add(whole.len() as u64);
        }
        row.push_formula(CellFormula { text, ..formula });
    }
}

/// What the attributes of `start`, an `f` in `cell`, say; its text is not
/// read yet.
fn read(start: &BytesStart<'_>, cell: CellRef) -> CellFormula {
    let mut formula = CellFormula {
        cell,
        kind: FormulaKind::Normal,
        text: None,
        range: None,
        shared_index: None,
    };
    for attribute in start.attributes().flatten() {
        let value = attribute.normalized_value(XmlVersion::Implicit1_0).ok();
        let value = value.as_deref();
        match attribute.key.as_ref() {
            "t" => formula.kind = FormulaKind::of(value),
            "ref" => formula.range = value.and_then(|value| CellRange::parse(value).ok()),
            "si" => {
                let index = value.map(|value| value.trim_matches(is_space).parse());
                formula.shared_index = index.and_then(Result::ok);
            }
            _ => {}
        }
    }
    formula
}

impl<R> SheetRows<R> {
    /// Asks for the formulas of the rows read from here on:
    /// [`Row::formulas`] then lists the formula of every cell of the row
    /// that has one. Each formula's text is held to `max_formula_bytes`
    /// (`maxFormulaBytes`), counted in bytes before its escapes are undone,
    /// and the texts of one row together to `maxRowBytes`, counted apart
    /// from the row's values: a formula past either is
    /// [`FormulaText::TooLong`], and stops nothing. What a row has left is
    /// `maxRowBytes` less the texts kept, their escapes undone, and the next
    /// text is held to it by its bytes before they are undone.
    #[must_use]
    pub fn with_formulas(mut self, max_formula_bytes: Limit) -> Self {
        self.walk.formulas.max = Some(max_formula_bytes);
        self
    }
}
