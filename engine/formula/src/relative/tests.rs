//! Tests for `RelativeFormula`, driven through `read` and `shifted`.

mod exhaustive;
mod properties;

use crate::{RelativeFormula, Unshiftable};

/// `formula` shifted by `columns` and `rows`.
fn shifted(formula: &str, columns: i64, rows: i64) -> Result<String, Unshiftable> {
    RelativeFormula::read(formula.to_owned())?.shifted(columns, rows)
}

/// What `shifted` returns for a formula whose shifted text is `text`.
fn ok(text: &str) -> Result<String, Unshiftable> {
    Ok(text.to_owned())
}

/// Asserts that each formula shifted by `columns` and `rows` is the text
/// beside it.
fn assert_shifted(columns: i64, rows: i64, cases: &[(&str, &str)]) {
    for &(formula, expected) in cases {
        assert_eq!(shifted(formula, columns, rows), ok(expected), "{formula:?}");
    }
}

#[test]
fn a_relative_cell_shifted_one_row_down_names_the_cell_below() {
    assert_eq!(shifted("A1", 0, 1), ok("A2"));
}

#[test]
fn only_the_parts_of_a_cell_without_a_dollar_are_shifted() {
    assert_shifted(1, 1, &[("$A$1+$A1+A$1+A1", "$A$1+$A2+B$1+B2")]);
}

#[test]
fn a_part_shifted_by_zero_keeps_its_letter_case_and_leading_zero() {
    assert_shifted(0, 1, &[("a1", "a2"), ("A01", "A2")]);
    assert_shifted(1, 0, &[("a1", "B1"), ("A01", "B01")]);
    assert_shifted(0, 0, &[("a01+b:c+001:002", "a01+b:c+001:002")]);
}

#[test]
fn a_cell_is_shifted_whatever_is_before_or_after_it() {
    assert_shifted(
        1,
        1,
        &[
            ("Sheet1!A1", "Sheet1!B2"),
            ("'My A1 Sheet'!A1", "'My A1 Sheet'!B2"),
            ("Sheet1:Sheet3!A1", "Sheet1:Sheet3!B2"),
            ("'S1:S3'!A1", "'S1:S3'!B2"),
            ("[1]Sheet1!A1", "[1]Sheet1!B2"),
            (r"'C:\d\[b.xlsx]S'!A1:B2", r"'C:\d\[b.xlsx]S'!B2:C3"),
            ("#REF!A1", "#REF!B2"),
            ("A1:B2", "B2:C3"),
            ("A1#", "B2#"),
            ("@A1", "@B2"),
            ("A1%", "B2%"),
            ("Sheet1!A1:Sheet1!B2", "Sheet1!B2:Sheet1!C3"),
            ("A1:'Sheet 1'!B2", "B2:'Sheet 1'!C3"),
        ],
    );
}

#[test]
fn whole_columns_and_rows_are_shifted_along_their_own_axis_only() {
    assert_shifted(
        1,
        1,
        &[
            ("A:C", "B:D"),
            ("$A:C", "$A:D"),
            ("A:$C", "B:$C"),
            ("A : C", "B : D"),
            ("A\n:\r\n\tC", "B\n:\r\n\tD"),
            ("1:3", "2:4"),
            ("$1:3", "$1:4"),
            ("1:$3", "2:$3"),
            ("1 : 3", "2 : 4"),
            ("Sheet1!A:C", "Sheet1!B:D"),
            ("Sheet1!1:3", "Sheet1!2:4"),
        ],
    );
    assert_shifted(5, 0, &[("1:3", "1:3")]);
    assert_shifted(0, 5, &[("A:C", "A:C")]);
}

#[test]
fn text_that_is_not_a_reference_stays_as_it_is() {
    assert_shifted(
        1,
        1,
        &[
            ("T[a]+T[[#This Row],[A1]]", "T[a]+T[[#This Row],[A1]]"),
            ("Rate*2+1.5+1E3", "Rate*2+1.5+1E3"),
            (r#""A1"&A1"#, r#""A1"&B2"#),
            ("LOG10(A1)", "LOG10(B2)"),
            ("_xlfn.XLOOKUP(A1,B:B,C:C)", "_xlfn.XLOOKUP(B2,C:C,D:D)"),
            ("_xlpm.A1+A1", "_xlpm.A1+B2"),
            ("IF(TRUE,A1)", "IF(TRUE,B2)"),
            ("{1,2;3,4}+A1", "{1,2;3,4}+B2"),
        ],
    );
}

#[test]
fn a_range_whose_last_row_moves_above_its_first_is_not_reordered() {
    assert_shifted(0, -7, &[("SUM(A$5:A10)", "SUM(A$5:A3)")]);
}

#[test]
fn a_shifted_column_or_row_carries_into_another_digit() {
    assert_shifted(
        1,
        0,
        &[
            ("Z1", "AA1"),
            ("ZZ1", "AAA1"),
            ("AZ1", "BA1"),
            ("Z:ZZ", "AA:AAA"),
        ],
    );
    assert_shifted(-1, 0, &[("AA1", "Z1"), ("AAA1", "ZZ1")]);
    assert_shifted(0, 1, &[("A9", "A10"), ("9:99", "10:100")]);
}

/// Asserts that each formula shifted by its `columns` and `rows` leaves the
/// worksheet.
fn assert_off_sheet(cases: &[(&str, i64, i64)]) {
    for &(formula, columns, rows) in cases {
        assert_eq!(
            shifted(formula, columns, rows),
            Err(Unshiftable::OffSheet),
            "{formula:?} by {columns}, {rows}"
        );
    }
}

#[test]
fn a_reference_shifted_onto_an_edge_of_the_worksheet_is_written() {
    assert_shifted(1, 0, &[("XFC1", "XFD1"), ("XFC:XFC", "XFD:XFD")]);
    assert_shifted(-1, 0, &[("B1", "A1"), ("B:C", "A:B")]);
    assert_shifted(
        0,
        1,
        &[
            ("A1048575", "A1048576"),
            ("1048575:1048575", "1048576:1048576"),
        ],
    );
    assert_shifted(0, -1, &[("A2", "A1"), ("2:3", "1:2")]);
    assert_shifted(16_383, 1_048_575, &[("A1", "XFD1048576")]);
}

#[test]
fn a_reference_shifted_past_an_edge_of_the_worksheet_is_off_the_sheet() {
    assert_off_sheet(&[
        ("XFD1", 1, 0),
        ("XFD:XFD", 1, 0),
        ("A1", -1, 0),
        ("A:B", -1, 0),
        ("A1048576", 0, 1),
        ("1048576:1048576", 0, 1),
        ("A1", 0, -1),
        ("1:2", 0, -1),
        ("A1:XFD1", 1, 0),
        ("XFD1:A1", -1, 0),
        ("C3+XFD1+C3", 1, 0),
        ("C3+A1048576+C3", 0, 1),
    ]);
}

#[test]
fn any_difference_leaves_a_formula_of_absolute_references_as_it_is() {
    let formula = "$A$1+$A:$C+$1:$3";
    for difference in [i64::MIN, i64::MAX] {
        assert_shifted(difference, difference, &[(formula, formula)]);
    }
    assert_shifted(i64::MAX, 0, &[("$A1", "$A1")]);
    assert_shifted(0, i64::MIN, &[("A$1", "A$1")]);
}

#[test]
fn the_largest_differences_take_a_relative_reference_off_the_sheet() {
    assert_off_sheet(&[
        ("A1", i64::MAX, 0),
        ("A1", i64::MIN, 0),
        ("A1", 0, i64::MAX),
        ("A1", 0, i64::MIN),
    ]);
}

/// Asserts that reading each formula returns `reason`.
fn assert_unread(reason: Unshiftable, formulas: &[&str]) {
    for &formula in formulas {
        assert_eq!(
            RelativeFormula::read(formula.to_owned()).err(),
            Some(reason),
            "{formula:?}"
        );
    }
}

#[test]
fn a_formula_with_a_place_that_cannot_be_read_is_malformed() {
    let deep = format!("T{}{}", "[".repeat(65), "]".repeat(65));
    assert_unread(
        Unshiftable::Malformed,
        &[
            "\"abc",
            "'abc",
            "T[a",
            &deep,
            "A1~",
            "'S1'+A1",
            "_X0041_",
            "_xD800_",
            "\"_X0041_\"&A1",
            "\"_xD800_\"&A1",
            "\"_x0041_X0042_\"",
        ],
    );
}

#[test]
fn an_escape_left_in_the_decoded_text_is_not_decoded_again() {
    assert_shifted(
        0,
        1,
        &[
            ("_x0041_1+A1", "_x0041_1+A2"),
            ("\"_x0041_\"&A1", "\"_x0041_\"&A2"),
            ("_x+_xZZZZ_+A1", "_x+_xZZZZ_+A2"),
        ],
    );
}

#[test]
fn a_formula_that_can_be_read_two_ways_is_ambiguous() {
    assert_unread(
        Unshiftable::Ambiguous,
        &[
            // A word in the form of a cell where no cell reference starts
            // and no `(` follows.
            "A1 (B2)",
            "SUM(A1:A3 (B1:B2))",
            "LOG10 (A1)",
            "A1:Sheet1!B2",
            "$A$1:Sheet1!B2",
            "S1:S3!A1",
            "[1]S1:S3!A1",
            "S1!A1:S1!C1",
            "Sheet1!A1:S1!C1",
            "Q1!A1",
            "A1!B2",
            "A00000001",
            // A `!` that ends neither a sheet prefix nor a book.
            "app|topic!A1",
            "app|topic!A1:B2",
            "app|topic!Item+A1",
            "1:3!A1",
            "S!A:S!C",
            "Jan!A:Jan!C",
            "Sheet1!$A:Jan!$C",
            // A reference after a book and no sheet.
            "[1]!A1",
            "[1]!A:C",
            r"'C:\d\b.xlsx'!A1",
            r"'C:\d\[b.xlsx]'!A1",
            // A `:` outside columns, rows and sheet prefixes, with something
            // other than a cell, a table, a call or parentheses on one side.
            "1:3 (A1)",
            "$1:$3 (A1)",
            "A:T (B2)",
            "A:T(1)",
            "Sheet1!A:Sheet1!C",
            "Sheet1!1:Sheet1!3",
            "Sheet1!A1:Sheet1!D",
            "A:C:D",
            "A:C :D",
            "1:3:5",
            "A1:D",
            "D:A1",
            "A1:SUM (B1)",
            "A1.:B10",
            "A1#:B2",
            "A1:MyName",
            "Name:A1",
            "Start:End",
            "A1:A:A",
            "A1:#REF!",
            "A1:Sheet1!A:C",
            "Sheet1!A1:Sheet1!A:C",
            "00000001:00000003",
            // Whole columns or rows followed directly by something that may
            // make their last word part of a longer operand.
            "A:T[a]",
            "Sheet1!A:T[a]",
            "1:2024Feb!A1",
            "1:3A!B1",
            "A:S#",
            "A:B|c",
            // A 3-D prefix with no cell, column or row right after it.
            "A:Sheet1!C",
            "A:S!C",
            // A space of Unicode that a formula does not read as a space.
            "A1+\u{3000}B1",
        ],
    );
}

#[test]
fn a_formula_that_looks_ambiguous_but_reads_one_way_is_shifted() {
    assert_shifted(
        1,
        1,
        &[
            ("A1:IF(B1,C1,C2)", "B2:IF(C2,D2,D3)"),
            ("A1:INDEX(A:A,3)", "B2:INDEX(B:B,3)"),
            ("A1:OFFSET(A1,1,0)", "B2:OFFSET(B2,1,0)"),
            ("IF(A1,B1,C1):D1", "IF(B2,C2,D2):E2"),
            ("_xlfn.ANCHORARRAY(A1):B2", "_xlfn.ANCHORARRAY(B2):C3"),
            ("(A1):(B2)", "(B2):(C3)"),
            ("@A1:B2", "@B2:C3"),
            ("A1:B2:C3", "B2:C3:D4"),
            ("Sheet1!A1:Sheet1!C3", "Sheet1!B2:Sheet1!D4"),
            ("Sheet1!A1:Jan!C1", "Sheet1!B2:Jan!D2"),
            ("Table1[a]:Table1[b]", "Table1[a]:Table1[b]"),
            ("Table1[[#This Row],[A1]]", "Table1[[#This Row],[A1]]"),
            ("Jan:Mar!A1", "Jan:Mar!B2"),
            ("A:C!B1", "A:C!C2"),
            ("'S1:S3'!A1", "'S1:S3'!B2"),
            ("'[1]S1'!A1", "'[1]S1'!B2"),
            ("[1]!MyFn(A1)", "[1]!MyFn(B2)"),
            (r#"IF(A1="a:b",1,2)"#, r#"IF(B2="a:b",1,2)"#),
            (r#""A1:B2""#, r#""A1:B2""#),
            (r#"LOG10(A1)&"A1""#, r#"LOG10(B2)&"A1""#),
            ("{1,2}", "{1,2}"),
            ("SUM (A1)", "SUM (B2)"),
            ("A:C [a]", "B:D [a]"),
            ("SUM(A:C,1:3)*A:C%", "SUM(B:D,2:4)*B:D%"),
            ("{A:C;1:3}", "{B:D;2:4}"),
            ("A1 B2", "B2 C3"),
        ],
    );
}

#[test]
fn a_formula_with_a_parenthesis_left_open_is_shifted_without_closing_it() {
    assert_shifted(1, 1, &[("SUM(A1", "SUM(B2"), ("((A1+B2", "((B2+C3")]);
}

#[test]
fn a_formula_of_64_kib_of_cells_is_shifted() {
    let cells = 65_536 / "A1,".len();
    assert_shifted(0, 1, &[(&"A1,".repeat(cells), &"A2,".repeat(cells))]);
}

#[test]
fn the_shifted_text_is_at_most_five_times_as_long() {
    assert_shifted(16_383, 1_048_575, &[("A1", "XFD1048576")]);
    assert_shifted(0, 1_048_573, &[("1:3", "1048574:1048576")]);
    let formula = "A1 ".repeat(1_000) + "A1";
    let expected = "XFD1048576 ".repeat(1_000) + "XFD1048576";
    assert_shifted(16_383, 1_048_575, &[(&formula, &expected)]);
}

#[test]
fn a_formula_of_deeply_nested_parentheses_is_shifted() {
    let (open, close) = ("(".repeat(10_000), ")".repeat(10_000));
    let formula = format!("{open}A1{close}");
    let expected = format!("{open}B2{close}");
    assert_shifted(1, 1, &[(&formula, &expected)]);
}

#[test]
fn each_reason_displays_what_stops_the_shift() {
    let shown: Vec<String> = [
        Unshiftable::Malformed,
        Unshiftable::Ambiguous,
        Unshiftable::OffSheet,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        shown,
        [
            "the formula has a place that cannot be read",
            "the formula can be read in two ways",
            "a shifted reference is off the worksheet",
        ]
    );
}
