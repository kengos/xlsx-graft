//! `cell_refusal`: the `cell_in_formula` refusal of the error the engine
//! returns, and what is not one.

use super::cell_refusal;
use crate::write::book::CellLines;
use crate::write::stop::{Extra, Stop};
use std::collections::BTreeMap;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::{FormulaRange, WriteError};

fn cell(text: &str) -> CellRef {
    CellRef::parse(text).unwrap()
}

fn error(part: &str, at: &str) -> WriteError {
    WriteError::CellInFormula {
        part: PartName::parse(part).unwrap(),
        cell: cell(at),
        range: CellRange::parse("E1:E10").unwrap(),
        formula: FormulaRange::Array,
    }
}

fn lines() -> CellLines {
    let mut lines = CellLines::new();
    let part = PartName::parse("/xl/worksheets/sheet2.xml").unwrap();
    lines.insert(part, BTreeMap::from([(cell("E5"), 7), (cell("B3"), 4)]));
    lines
}

#[test]
fn a_cell_in_a_formula_is_refused_at_the_line_of_the_op_that_wrote_it() {
    let stop = cell_refusal(&error("/xl/worksheets/sheet2.xml", "E5"), &lines()).unwrap();
    let Stop::Refused(refused) = stop else {
        panic!("not refused: {stop:?}");
    };
    let refused = *refused;
    assert_eq!(
        (
            refused.line,
            refused.op.as_str(),
            refused.pointer.as_str(),
            refused.reason,
            refused.hint.as_str(),
            refused.extra,
        ),
        (
            7,
            "cell",
            "/at",
            OpRefusal::CellInFormula,
            "E1:E10",
            Extra::default()
        )
    );
}

#[test]
fn an_error_for_a_cell_no_op_wrote_or_a_part_no_op_wrote_to_is_not_a_refusal() {
    // The same cell of another part, and another cell of the part.
    assert!(cell_refusal(&error("/xl/worksheets/sheet1.xml", "E5"), &lines()).is_none());
    assert!(cell_refusal(&error("/xl/worksheets/sheet2.xml", "E6"), &lines()).is_none());
    let other = WriteError::Unusable;
    assert!(cell_refusal(&other, &lines()).is_none());
}
