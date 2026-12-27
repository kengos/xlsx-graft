//! Unit tests for the facts about the formulas of a sheet's cells, driven
//! through `CellFormulas::row` and `CellFormulas::truncated`. `kinds` holds
//! the fact of one formula as written, `shared` the cells of a shared
//! formula, `arrays` the cells of an array formula, `limits` each limit, and
//! `properties` random rows.

mod arrays;
mod kinds;
mod limits;
mod properties;
mod shared;

use super::{CellFormulas, FormulaFact};
use crate::formula::{FormulaOmitted, StatedFormula};
use crate::open::open_book;
use crate::policy::limits::HostLimits;
use crate::sheet::tests::{rows_only, single};
use std::io::Cursor;
use xlsx_graft_diagnostics::{Diagnostics, Limit};
use xlsx_graft_read::{CellFormula, CellRange, CellRef, FormulaKind, FormulaText, Row, Value};
use xlsx_graft_spool::MemorySpools;

/// The facts of one call of `CellFormulas::row`, or of several.
type Facts = Vec<(CellRef, FormulaFact)>;

/// The cell `a1`.
fn at(a1: &str) -> CellRef {
    CellRef::parse(a1).unwrap()
}

/// The cells `a1`.
fn cells(a1: &[&str]) -> Vec<CellRef> {
    a1.iter().map(|a1| at(a1)).collect()
}

/// The range `a1`.
fn range(a1: &str) -> CellRange {
    CellRange::parse(a1).unwrap()
}

/// The whole text `text`.
fn whole(text: &str) -> Option<FormulaText> {
    Some(FormulaText::Whole(text.to_owned()))
}

/// A formula of kind `kind` in `cell` with the text `text`, no `ref` and no
/// `si`.
fn written(cell: CellRef, kind: FormulaKind, text: Option<FormulaText>) -> CellFormula {
    CellFormula {
        cell,
        kind,
        text,
        range: None,
        shared_index: None,
    }
}

/// A `t="normal"` formula in `a1`.
fn normal(a1: &str, text: &str) -> CellFormula {
    written(at(a1), FormulaKind::Normal, whole(text))
}

/// The first cell `a1` of the shared formula `si` over `over`.
fn head(a1: &str, si: u32, over: &str, text: &str) -> CellFormula {
    CellFormula {
        range: Some(range(over)),
        shared_index: Some(si),
        ..written(at(a1), FormulaKind::Shared, whole(text))
    }
}

/// A cell `a1` of the shared formula `si` with no text of its own.
fn child(a1: &str, si: u32) -> CellFormula {
    CellFormula {
        shared_index: Some(si),
        ..written(at(a1), FormulaKind::Shared, whole(""))
    }
}

/// An array formula in `a1` over `over`.
fn array(a1: &str, over: &str, text: &str) -> CellFormula {
    CellFormula {
        range: Some(range(over)),
        ..written(at(a1), FormulaKind::Array, whole(text))
    }
}

/// The formula `text` of a cell that is not the first cell of an array formula.
fn stated(text: &str) -> FormulaFact {
    FormulaFact::Own {
        formula: StatedFormula::Stated(text.to_owned()),
        array: None,
        shared_from: None,
    }
}

/// A formula left out for `reason`.
fn omitted(reason: FormulaOmitted) -> FormulaFact {
    FormulaFact::Own {
        formula: StatedFormula::Omitted(reason),
        array: None,
        shared_from: None,
    }
}

/// A shared formula of the first cell `a1` that is not written for a cell.
fn not_written(a1: &str) -> FormulaFact {
    FormulaFact::Own {
        formula: StatedFormula::Omitted(FormulaOmitted::Shared),
        array: None,
        shared_from: Some(at(a1)),
    }
}

/// The fact of the first cell of an array formula over `over`.
fn first_of_array(formula: StatedFormula, over: &str) -> FormulaFact {
    FormulaFact::Own {
        formula,
        array: Some(range(over)),
        shared_from: None,
    }
}

/// The fact of a cell whose value is a result of the array formula in `a1`.
fn result_of(a1: &str) -> FormulaFact {
    FormulaFact::ArrayResult { from: at(a1) }
}

/// The facts listed with their cells in A1.
fn facts(listed: &[(&str, FormulaFact)]) -> Facts {
    (listed.iter())
        .map(|(a1, fact)| (at(a1), fact.clone()))
        .collect()
}

/// The facts of every cell of `formulas`, which hold no value, asked in one
/// call of a new `CellFormulas`.
fn all_of(formulas: &[CellFormula]) -> Facts {
    CellFormulas::new().row(formulas, [], |_| true)
}

#[test]
fn a_sheet_read_from_its_xml_gives_the_facts_of_its_cells() {
    let sheet = rows_only(concat!(
        r#"<row r="2"><c r="C2"><f t="shared" ref="C2:C3" si="0">A2*B2</f><v>2</v></c></row>"#,
        r#"<row r="3"><c r="C3"><f t="shared" si="0"/><v>12</v></c>"#,
        r#"<c r="E3"><f t="array" ref="E3:E5">SEQUENCE(3)</f><v>1</v></c></row>"#,
        r#"<row r="4"><c r="D4"><f>1+1</f></c><c r="E4"><v>2</v></c></row>"#,
        r#"<row r="5"><c r="E5"><v>3</v></c></row>"#,
    ));
    let mut diagnostics = Diagnostics::new();
    let book = open_book(
        Cursor::new(single(&sheet)),
        &HostLimits::default(),
        &mut MemorySpools,
        &mut diagnostics,
    )
    .unwrap();
    let mut rows = (book.open_rows(0).unwrap()).with_formulas(Limit::policy_of(1_000));
    let mut row = Row::new();
    let mut formulas = CellFormulas::new();
    let mut found = Vec::new();
    while rows.next_row(&mut row, &mut diagnostics).unwrap() {
        let number = row.number();
        let valued = (1..)
            .zip(row.values())
            .filter(|(_, value)| !matches!(value, Value::Empty))
            .filter_map(|(column, _)| CellRef::new(column, number));
        found.extend(formulas.row(row.formulas(), valued, |_| true));
    }
    assert_eq!(
        found,
        facts(&[
            ("C2", stated("A2*B2")),
            ("C3", stated("A3*B3")),
            (
                "E3",
                first_of_array(StatedFormula::Stated("SEQUENCE(3)".to_owned()), "E3:E5")
            ),
            ("D4", stated("1+1")),
            ("E4", result_of("E3")),
            ("E5", result_of("E3")),
        ])
    );
}
