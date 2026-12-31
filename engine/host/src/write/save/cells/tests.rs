//! `cell_refusal`: the `cell_in_formula` refusal of the error the engine
//! returns, and what is not one.

use super::cell_refusal;
use crate::write::book::{CellLines, Written};
use crate::write::existing::Writer;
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

/// The lines of the part `sheet2.xml`: `E5` and `B3` were written by the
/// `cell` ops on lines 7 and 4, and each `(range, line)` of `clears` is a range
/// a `merge` op with `clearValues` on that line cleared.
fn lines_with(clears: &[(&str, u64)]) -> CellLines {
    let mut lines = CellLines::new();
    let part = PartName::parse("/xl/worksheets/sheet2.xml").unwrap();
    let cells = BTreeMap::from([
        (
            cell("E5"),
            Writer {
                line: 7,
                op: "cell",
            },
        ),
        (
            cell("B3"),
            Writer {
                line: 4,
                op: "cell",
            },
        ),
    ]);
    let clears = clears
        .iter()
        .map(|(range, line)| (CellRange::parse(range).unwrap(), *line))
        .collect();
    lines.insert(part, Written { cells, clears });
    lines
}

fn lines() -> CellLines {
    lines_with(&[])
}

/// The line, the name of the op and the pointer `cell_refusal` gives for the
/// cell `at` of `sheet2.xml`.
fn place(at: &str, lines: &CellLines) -> Option<(u64, String, String)> {
    let stop = cell_refusal(&error("/xl/worksheets/sheet2.xml", at), lines)?;
    let Stop::Refused(refused) = stop else {
        panic!("not refused: {stop:?}");
    };
    Some((refused.line, refused.op, refused.pointer))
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

#[test]
fn a_cell_a_merge_cleared_is_refused_at_the_merge_when_its_line_is_after_the_line_of_the_cell_op() {
    let merge = |line| Some((line, String::from("merge"), String::from("/range")));
    let cell = |line| Some((line, String::from("cell"), String::from("/at")));
    // The merge on line 9 is after the cell op on line 7, the one on line 5
    // before it.
    assert_eq!(place("E5", &lines_with(&[("D5:F6", 9)])), merge(9));
    assert_eq!(place("E5", &lines_with(&[("D5:F6", 5)])), cell(7));
    // Of two merges that clear the cell, the refusal is at the later line.
    assert_eq!(
        place("E5", &lines_with(&[("D5:F6", 9), ("E4:E6", 12)])),
        merge(12)
    );
    assert_eq!(
        place("E5", &lines_with(&[("D5:F6", 12), ("E4:E6", 9)])),
        merge(12)
    );
    // For a cell no `cell` op wrote, the refusal is at the line of the merge.
    assert_eq!(place("E6", &lines_with(&[("D5:F6", 5)])), merge(5));
}

#[test]
fn a_merge_that_clears_values_clears_the_cells_of_its_range_other_than_its_top_left_cell() {
    let merge = |line| Some((line, String::from("merge"), String::from("/range")));
    // The merge does not clear its top-left cell E5, so the refusal is at the
    // line of the `cell` op.
    let kept = lines_with(&[("E5:F6", 9)]);
    assert_eq!(
        place("E5", &kept),
        Some((7, String::from("cell"), String::from("/at")))
    );
    assert_eq!(place("F5", &kept), merge(9));
    assert_eq!(place("E6", &kept), merge(9));
    assert_eq!(place("F6", &kept), merge(9));
    // The cells next to the range are not in it, so the merge does not clear
    // them, and no `cell` op wrote them: they are not refused.
    for outside in ["D5", "G5", "E4", "E7", "D6", "G6", "F7", "F4"] {
        assert_eq!(place(outside, &kept), None, "{outside}");
    }
}
