//! The cells of an array formula: which values it gave.

use super::{
    CellFormulas, Facts, array, at, cells, facts, first_of_array, normal, omitted, result_of,
    stated,
};
use crate::formula::{FormulaOmitted, StatedFormula};
use xlsx_graft_read::{CellFormula, CellRef};

/// The fact of the first cell of an array formula `1` over `over`.
fn one(over: &str) -> super::FormulaFact {
    first_of_array(StatedFormula::Stated("1".to_owned()), over)
}

/// The facts of the rows given in order, each with its formulas and its cells
/// with a value, all cells asked.
fn read(rows: &[(&[CellFormula], &[&str])]) -> Facts {
    let mut formulas = CellFormulas::new();
    (rows.iter())
        .flat_map(|(written, valued)| formulas.row(written, cells(valued), |_| true))
        .collect()
}

#[test]
fn the_values_in_the_range_are_from_the_first_cell() {
    let first = [array("C1", "C1:E3", "1")];
    assert_eq!(
        read(&[
            (&first, &["B1", "C1", "D1", "E1", "F1"]),
            (&[], &["B3", "C3", "E3", "F3"]),
            (&[], &["C4", "D4"]),
        ]),
        facts(&[
            ("C1", one("C1:E3")),
            ("D1", result_of("C1")),
            ("E1", result_of("C1")),
            ("C3", result_of("C1")),
            ("E3", result_of("C1")),
        ])
    );
}

#[test]
fn a_cell_with_an_f_of_its_own_has_no_value_from_an_array() {
    let first = [array("A1", "A1:D3", "1")];
    let second = [normal("B2", "2"), normal("C2", "")];
    assert_eq!(
        read(&[(&first, &[]), (&second, &["A2", "B2", "C2", "D2"])]),
        facts(&[
            ("A1", one("A1:D3")),
            ("A2", result_of("A1")),
            ("B2", stated("2")),
            ("D2", result_of("A1")),
        ])
    );
}

#[test]
fn a_formula_left_out_still_has_its_range_and_its_values() {
    let mut first = array("A1", "A1:A2", "1");
    first.text = None;
    assert_eq!(
        read(&[(&[first], &[]), (&[], &["A2"])]),
        facts(&[
            (
                "A1",
                first_of_array(StatedFormula::Omitted(FormulaOmitted::Unreadable), "A1:A2")
            ),
            ("A2", result_of("A1")),
        ])
    );
}

#[test]
fn an_array_formula_of_one_cell_gives_no_value_to_another() {
    let first = [array("B1", "B1", "1")];
    assert_eq!(
        read(&[(&first, &["A1", "B1", "C1"]), (&[], &["B2"])]),
        facts(&[("B1", one("B1"))])
    );
}

#[test]
fn the_range_that_reaches_furthest_down_wins_and_a_tie_goes_to_the_first_read() {
    let third_row = |first: CellFormula, second: CellFormula| {
        let found = read(&[(&[first], &[]), (&[second], &[]), (&[], &["C3"])]);
        found.last().cloned().unwrap()
    };
    let from = |a1| (at("C3"), result_of(a1));
    assert_eq!(
        [
            third_row(array("A1", "A1:C3", "1"), array("B2", "B2:D9", "1")),
            third_row(array("A1", "A1:C9", "1"), array("B2", "B2:D5", "1")),
            third_row(array("A1", "A1:C5", "1"), array("B2", "B2:D5", "1")),
            third_row(array("B1", "B1:C5", "1"), array("A2", "A2:C5", "1")),
            // A range of 128 columns and one of two.
            third_row(array("A1", "A1:DX3", "1"), array("B2", "B2:C3", "1")),
            third_row(array("B1", "B1:C3", "1"), array("A2", "A2:DX3", "1")),
            third_row(array("A1", "A1:DX3", "1"), array("B2", "B2:C4", "1")),
            third_row(array("B1", "B1:C3", "1"), array("A2", "A2:DX4", "1")),
        ],
        ["B2", "A1", "A1", "B1", "A1", "B1", "B2", "A2"].map(from)
    );
}

#[test]
fn a_range_covers_its_columns_up_to_its_edges_and_no_others() {
    // The first and last column of a range, then the columns of a value the
    // range covers and of one it does not.
    type Case = (u16, u16, &'static [u16], &'static [u16]);
    let cases: [Case; 10] = [
        (1, 128, &[1, 127, 128], &[129, 256]),
        (1, 129, &[1, 128, 129], &[130, 257]),
        (2, 127, &[2, 64, 127], &[1, 128, 129]),
        (128, 256, &[128, 129, 255, 256], &[1, 127, 257]),
        (129, 257, &[129, 256, 257], &[1, 128, 258]),
        (
            100,
            400,
            &[100, 128, 129, 256, 257, 384, 385, 400],
            &[99, 401, 512],
        ),
        (
            1,
            16_384,
            &[1, 128, 129, 8_192, 16_256, 16_257, 16_384],
            &[],
        ),
        (16_257, 16_384, &[16_257, 16_384], &[128, 16_256]),
        (16_256, 16_384, &[16_256, 16_257, 16_384], &[16_255]),
        (16_300, 16_383, &[16_300, 16_383], &[16_299, 16_384]),
    ];
    for (first, last, covered, not) in cases {
        let cell = |column, row| CellRef::new(column, row).unwrap();
        let start = cell(first, 1);
        let over = format!("{start}:{}", cell(last, 2));
        let mut valued: Vec<CellRef> = covered.iter().chain(not).map(|&c| cell(c, 2)).collect();
        valued.sort_unstable();
        let mut formulas = CellFormulas::new();
        formulas.row(&[array(&start.to_string(), &over, "1")], [], |_| true);
        let expected: Facts = (covered.iter())
            .map(|&column| (cell(column, 2), result_of(&start.to_string())))
            .collect();
        assert_eq!(formulas.row(&[], valued, |_| true), expected, "{over}");
    }
}

#[test]
fn only_the_cells_asked_are_returned_and_every_range_is_remembered() {
    let mut formulas = CellFormulas::new();
    let asked = |cell: CellRef| cell == at("B2") || cell == at("B3");
    let first = [array("A1", "A1:B3", "1"), normal("C1", "1")];
    assert_eq!(formulas.row(&first, cells(&["A1", "B1"]), asked), vec![]);
    assert_eq!(
        formulas.row(&[], cells(&["A2", "B2"]), asked),
        facts(&[("B2", result_of("A1"))])
    );
    assert_eq!(
        formulas.row(&[], cells(&["A3", "B3"]), asked),
        facts(&[("B3", result_of("A1"))])
    );
}

#[test]
fn a_value_in_no_array_formula_has_no_fact() {
    assert_eq!(read(&[(&[], &["A1", "XFD1"])]), vec![]);
    assert_eq!(
        read(&[(&[array_without_ref()], &["B1"])]),
        facts(&[("A1", omitted(FormulaOmitted::Unreadable))])
    );
}

/// An array formula in `A1` with no `ref`.
fn array_without_ref() -> CellFormula {
    let mut formula = array("A1", "A1:B1", "1");
    formula.range = None;
    formula
}
