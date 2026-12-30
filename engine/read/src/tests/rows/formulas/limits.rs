//! The limits the text of formulas is held to: one formula to the limit
//! asked for, and the formulas of a row together to `maxRowBytes`, counted
//! apart from the values.

use super::{Found, ReadLimits, normal, read_sheet, row, too_long, worksheet};
use crate::tests::rows::SHEET;
use xlsx_graft_diagnostics::{Diagnostic, Limit};

/// The rows of a sheet whose `sheetData` holds `body`, read without a
/// diagnostic under `maxFormulaBytes` `max_formula` and `maxRowBytes`
/// `max_row`.
fn limited(body: &str, max_formula: u64, max_row: u64) -> Vec<Found> {
    let limits = ReadLimits {
        max_row_bytes: Limit::policy_of(max_row),
        ..ReadLimits::default()
    };
    let (rows, seen) = read_sheet(&worksheet(body), max_formula, &limits);
    assert_eq!(seen, vec![], "{body}");
    rows
}

#[test]
fn a_formula_longer_than_the_limit_in_bytes_as_written_is_too_long() {
    let body = concat!(
        "<row><c><f>1234567</f></c><c><f>12345678</f></c>",
        "<c><f>12<![CDATA[3456]]>78</f></c><c><f>ああa</f></c>",
        "<c><f>ああab</f></c><c><f>_x0041_</f></c><c><f>_x0041_b</f></c></row>",
    );
    assert_eq!(
        limited(body, 7, 1_000),
        vec![row(
            1,
            &["", "", "", "", "", "", ""],
            &[
                normal("A1", "1234567"),
                too_long("B1"),
                too_long("C1"),
                normal("D1", "ああa"),
                too_long("E1"),
                normal("F1", "A"),
                too_long("G1"),
            ]
        )]
    );
}

#[test]
fn a_limit_of_0_takes_the_empty_formula_alone() {
    let body = "<row><c><f/></c><c><f>1</f></c></row>";
    assert_eq!(
        limited(body, 0, 1_000),
        vec![row(1, &["", ""], &[normal("A1", ""), too_long("B1")])]
    );
}

#[test]
fn the_formulas_of_a_row_together_are_held_to_max_row_bytes() {
    let body = concat!(
        "<row><c><f>123456</f></c><c><f>7890</f></c><c><f>1</f></c></row>",
        "<row><c><f>123456</f></c><c><f>78901</f></c><c><f>abcd</f></c>",
        "<c><f>e</f></c></row>",
        "<row><c><f>1234567890</f></c></row>",
    );
    assert_eq!(
        limited(body, 100, 10),
        vec![
            row(
                1,
                &["", "", ""],
                &[normal("A1", "123456"), normal("B1", "7890"), too_long("C1")]
            ),
            row(
                2,
                &["", "", "", ""],
                &[
                    normal("A2", "123456"),
                    too_long("B2"),
                    normal("C2", "abcd"),
                    too_long("D2"),
                ]
            ),
            row(3, &[""], &[normal("A3", "1234567890")]),
        ]
    );
}

#[test]
fn a_row_counts_the_text_it_holds_after_the_escapes_are_undone() {
    let body = "<row><c><f>_x0041_</f></c><c><f>123456789</f></c><c><f>1</f></c></row>";
    assert_eq!(
        limited(body, 100, 10),
        vec![row(
            1,
            &["", "", ""],
            &[normal("A1", "A"), normal("B1", "123456789"), too_long("C1")]
        )]
    );
}

#[test]
fn the_text_of_formulas_does_not_count_against_the_values() {
    let body = concat!(
        r#"<row><c t="str"><f>123456</f><v>abc</v></c>"#,
        r#"<c t="str"><f>7</f><v>def</v></c></row>"#,
    );
    assert_eq!(
        limited(body, 100, 6),
        vec![row(
            1,
            &["s:abc", "s:def"],
            &[normal("A1", "123456"), too_long("B1")]
        )]
    );
}

#[test]
fn a_value_past_max_row_bytes_stops_the_reading_also_when_formulas_are_asked_for() {
    let body = concat!(
        r#"<row><c t="str"><f>1</f><v>abcdef</v></c></row>"#,
        r#"<row><c t="str"><f>2</f><v>abc</v></c>"#,
        r#"<c t="str"><f>3</f><v>defg</v></c></row>"#,
    );
    let limits = ReadLimits {
        max_row_bytes: Limit::policy_of(6),
        ..ReadLimits::default()
    };
    let too_large = Diagnostic::RowTooLarge {
        row: 2,
        size: 7,
        limit: Limit::policy_of(6),
    };
    assert_eq!(
        read_sheet(&worksheet(body), 100, &limits),
        (
            vec![row(1, &["s:abcdef"], &[normal("A1", "1")])],
            vec![(too_large, SHEET.to_owned())]
        )
    );
}
