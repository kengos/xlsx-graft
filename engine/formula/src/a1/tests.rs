//! Tests of `a1_references` on formulas read by `analyze`: the form and the
//! span of each reference, the sheet prefix before it, and the columns and
//! rows written with whitespace.

use crate::{A1Kind, A1Reference, A1References, Span, a1_references, analyze};

fn reference(kind: A1Kind, start: usize, end: usize, prefix: Option<usize>) -> A1Reference {
    A1Reference {
        kind,
        span: Span { start, end },
        prefix,
    }
}

fn cell(start: usize, end: usize, prefix: Option<usize>) -> A1Reference {
    reference(A1Kind::Cell, start, end, prefix)
}

fn area(start: usize, end: usize, prefix: Option<usize>) -> A1Reference {
    reference(A1Kind::Area, start, end, prefix)
}

fn columns(start: usize, end: usize, prefix: Option<usize>) -> A1Reference {
    reference(A1Kind::Columns, start, end, prefix)
}

fn rows(start: usize, end: usize, prefix: Option<usize>) -> A1Reference {
    reference(A1Kind::Rows, start, end, prefix)
}

/// Asserts, for each case, that `a1_references` of the formula read by
/// `analyze` equals the case's `whole` references and `spaced` spans.
fn check(cases: Vec<(&str, Vec<A1Reference>, Vec<Span>)>) {
    for (formula, whole, spaced) in cases {
        assert_eq!(
            a1_references(&analyze(formula)),
            A1References { whole, spaced },
            "{formula}"
        );
    }
}

#[test]
fn a_cell_and_two_cells_joined_by_a_colon_are_references() {
    check(vec![
        ("A1", vec![cell(0, 2, None)], vec![]),
        ("$A$1:$B$2", vec![area(0, 9, None)], vec![]),
        // Cells are paired from the left: the second cell of an area is not the
        // first cell of another.
        ("A1:B2:C3", vec![area(0, 5, None), cell(6, 8, None)], vec![]),
        (
            "A1:B2:C3:D4",
            vec![area(0, 5, None), area(6, 11, None)],
            vec![],
        ),
        (
            "SUM(Lists!X1,A1:B2:C3)",
            vec![
                cell(10, 12, Some(0)),
                area(13, 18, None),
                cell(19, 21, None),
            ],
            vec![],
        ),
    ]);
}

#[test]
fn two_cells_with_more_than_a_colon_between_them_are_two_references() {
    check(vec![
        ("A1 : B2", vec![cell(0, 2, None), cell(5, 7, None)], vec![]),
        ("A1 :B2", vec![cell(0, 2, None), cell(4, 6, None)], vec![]),
        ("A1: B2", vec![cell(0, 2, None), cell(4, 6, None)], vec![]),
        ("A1,B2", vec![cell(0, 2, None), cell(3, 5, None)], vec![]),
        // A cell is joined with a cell only, not with columns.
        (
            "A1:B:C",
            vec![cell(0, 2, None), columns(3, 6, None)],
            vec![],
        ),
        (
            "INDEX(A:A,1):B2",
            vec![columns(6, 9, None), cell(13, 15, None)],
            vec![],
        ),
    ]);
}

#[test]
fn a_reference_has_the_prefix_whose_operand_starts_at_the_reference() {
    check(vec![
        ("Lists!A1:B2", vec![area(6, 11, Some(0))], vec![]),
        (
            "Lists!A1:Lists!B2",
            vec![cell(6, 8, Some(0)), cell(15, 17, Some(1))],
            vec![],
        ),
        // The operand of `Lists!` is `A1` alone, so `B2` has no prefix.
        (
            "Lists!A1 : B2",
            vec![cell(6, 8, Some(0)), cell(11, 13, None)],
            vec![],
        ),
        // `analyze` gives `B2` the location `Lists`, and the operand of
        // `Lists!` is `A1: B2`, but no prefix is written right before `B2`.
        (
            "Lists!A1: B2",
            vec![cell(6, 8, Some(0)), cell(10, 12, None)],
            vec![],
        ),
        (
            "SUM(Lists!A1: B2)",
            vec![cell(10, 12, Some(0)), cell(14, 16, None)],
            vec![],
        ),
        (
            "Lists!A1+B2",
            vec![cell(6, 8, Some(0)), cell(9, 11, None)],
            vec![],
        ),
        ("Lists! A1", vec![cell(7, 9, Some(0))], vec![]),
        ("'O''Neil 1'!A1", vec![cell(12, 14, Some(0))], vec![]),
        ("[1]Sheet1!A1", vec![cell(10, 12, Some(0))], vec![]),
        ("Sheet1:Sheet3!A1", vec![cell(14, 16, Some(0))], vec![]),
        ("Lists!A:A", vec![columns(6, 9, Some(0))], vec![]),
        // `Lists!` has no operand.
        ("Lists!(A1)", vec![cell(7, 9, None)], vec![]),
        ("Lists!1+A1", vec![cell(8, 10, None)], vec![]),
        // A book alone is not a sheet prefix.
        ("[1]!A1", vec![cell(4, 6, None)], vec![]),
        // A cell or an area after a reference that has a prefix: the second has
        // a prefix only when one is written right before it.
        (
            "Lists!A1:B2:C3",
            vec![area(6, 11, Some(0)), cell(12, 14, None)],
            vec![],
        ),
        (
            "Lists!A1:Lists!B2:C3",
            vec![cell(6, 8, Some(0)), area(15, 20, Some(1))],
            vec![],
        ),
        (
            "SUM(Lists!A1:Lists!B2:C3)",
            vec![cell(10, 12, Some(0)), area(19, 24, Some(1))],
            vec![],
        ),
    ]);
}

#[test]
fn whole_columns_and_rows_are_references_unless_they_hold_whitespace() {
    let span = |start, end| Span { start, end };
    check(vec![
        ("A:C", vec![columns(0, 3, None)], vec![]),
        ("Lists!1:3", vec![rows(6, 9, Some(0))], vec![]),
        ("A :C", vec![], vec![span(0, 4)]),
        ("1 : 3", vec![], vec![span(0, 5)]),
        ("A :C+1 : 3", vec![], vec![span(0, 4), span(5, 10)]),
        ("A:\tC", vec![], vec![span(0, 4)]),
        ("1\r\n:3", vec![], vec![span(0, 5)]),
        ("1\r:3", vec![], vec![span(0, 4)]),
        (
            "Lists!A:\nC+1:3",
            vec![rows(11, 14, None)],
            vec![span(6, 10)],
        ),
    ]);
}

#[test]
fn tables_names_and_error_values_are_not_listed() {
    check(vec![
        ("T[a]", vec![], vec![]),
        ("T[a]+A1", vec![cell(5, 7, None)], vec![]),
        ("Items", vec![], vec![]),
        ("Lists!#REF!", vec![], vec![]),
        ("Lists!#REF!+A1", vec![cell(12, 14, None)], vec![]),
    ]);
}

#[test]
fn a_colon_written_as_an_escape_joins_two_cells_into_an_area() {
    // `_x003A_` is `:`, and the span is of the decoded text, `A1:B2`.
    check(vec![("A1_x003A_B2", vec![area(0, 5, None)], vec![])]);
}

#[test]
fn a_full_width_space_is_part_of_a_word_and_makes_no_columns() {
    check(vec![("A\u{3000}:C", vec![], vec![])]);
}
