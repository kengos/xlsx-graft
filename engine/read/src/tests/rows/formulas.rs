//! The formulas of a worksheet's rows, asked for with
//! `SheetRows::with_formulas`, and the helpers the files under `formulas/`
//! share. `read_sheet`, and so each helper that calls it, also reads the
//! sheet without asking for formulas, and asserts that both readings give
//! the same row numbers, values and diagnostics.

mod limits;
mod reading;
mod unchanged;
mod unreadable;

use super::{NS, Seen, book_of, open_with, seen, show, worksheet};
use crate::{CellFormula, CellRange, CellRef, FormulaKind, FormulaText, ReadLimits, Row};
use std::rc::Rc;
use xlsx_graft_diagnostics::{Diagnostics, Limit};

/// A row read: its number, its values shown, and its formulas.
type Found = (u32, Vec<String>, Vec<CellFormula>);

/// Every row of the sheet `sheet` read under `limits`, asking for formulas
/// of at most `max_formula` bytes, or not asking when `None`, all rows in
/// the one `row`; and what was found.
fn collect(
    sheet: &str,
    max_formula: Option<u64>,
    limits: &ReadLimits,
    row: &mut Row,
) -> (Vec<Found>, Seen) {
    let mut diagnostics = Diagnostics::new();
    let book = open_with(book_of(sheet), limits, Rc::default(), &mut diagnostics).unwrap();
    let mut rows = book.rows(0).unwrap();
    if let Some(max) = max_formula {
        rows = rows.with_formulas(Limit::policy_of(max));
    }
    let mut found = Vec::new();
    while rows.next_row(row, &mut diagnostics).unwrap() {
        let values = row.values().map(show).collect();
        found.push((row.number(), values, row.formulas().to_vec()));
    }
    (found, seen(diagnostics))
}

/// What asking for formulas of at most `max_formula` bytes reads of the
/// sheet `sheet` under `limits`.
fn read_sheet(sheet: &str, max_formula: u64, limits: &ReadLimits) -> (Vec<Found>, Seen) {
    let asked = collect(sheet, Some(max_formula), limits, &mut Row::new());
    let not_asked = collect(sheet, None, limits, &mut Row::new());
    let without_formulas: Vec<Found> = (asked.0.iter())
        .map(|(number, values, _)| (*number, values.clone(), Vec::new()))
        .collect();
    assert_eq!(not_asked, (without_formulas, asked.1.clone()), "{sheet}");
    asked
}

/// The rows of a sheet whose `sheetData` holds `body`, which must read
/// without a diagnostic, asking for formulas of at most 1,000 bytes.
fn formulas(body: &str) -> Vec<Found> {
    let (rows, seen) = read_sheet(&worksheet(body), 1_000, &ReadLimits::default());
    assert_eq!(seen, vec![], "{body}");
    rows
}

/// A worksheet in which `mc:Ignorable` names `urn:o` (`o`), whose
/// `sheetData` holds `body`.
fn ignoring_worksheet(body: &str) -> String {
    format!(
        r#"<worksheet xmlns="{NS}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:o="urn:o" mc:Ignorable="o"><sheetData>{body}</sheetData></worksheet>"#
    )
}

/// `(number, values, formulas)`.
fn row(number: u32, values: &[&str], formulas: &[CellFormula]) -> Found {
    let values = values.iter().map(|&value| value.to_owned()).collect();
    (number, values, formulas.to_vec())
}

/// The cell `a1`.
fn at(a1: &str) -> CellRef {
    CellRef::parse(a1).unwrap()
}

/// The range `a1`.
fn range(a1: &str) -> Option<CellRange> {
    Some(CellRange::parse(a1).unwrap())
}

/// A formula of kind `kind` in `a1` whose text is `text`, with no `ref` and
/// no `si`.
fn formula(a1: &str, kind: FormulaKind, text: &str) -> CellFormula {
    CellFormula {
        cell: at(a1),
        kind,
        text: Some(FormulaText::Whole(text.to_owned())),
        range: None,
        shared_index: None,
    }
}

/// A `t="normal"` formula in `a1` whose text is `text`.
fn normal(a1: &str, text: &str) -> CellFormula {
    formula(a1, FormulaKind::Normal, text)
}

/// A formula in `a1` with no text kept, since an element stands inside it.
fn without_text(a1: &str) -> CellFormula {
    CellFormula {
        text: None,
        ..normal(a1, "")
    }
}

/// A formula in `a1` whose text is longer than the limit asked for, or than
/// what its row has left of `maxRowBytes`.
fn too_long(a1: &str) -> CellFormula {
    CellFormula {
        text: Some(FormulaText::TooLong),
        ..normal(a1, "")
    }
}
