//! The formulas read: their kinds, `ref` and `si`, the cells and rows they
//! come with, and their text as written.

use super::{Found, NS, ReadLimits, formula, formulas, normal, range, read_sheet, row};
use crate::tests::STRICT_NS;
use crate::{CellFormula, FormulaKind};

#[test]
fn each_kind_comes_with_its_ref_and_si() {
    let body = concat!(
        r#"<row r="1"><c r="A1"><f>1+1</f><v>2</v></c>"#,
        r#"<c r="B1"><f t="shared" ref="B1:B3" si="0">A1*2</f><v>4</v></c>"#,
        r#"<c r="C1"><f t="array" ref="C1:C2">A1:A2*2</f><v>6</v></c>"#,
        r#"<c r="D1"><f t="dataTable" ref="D1:E2" dt2D="0" dtr="1" r1="A1"/><v>8</v></c>"#,
        r#"<c r="E1"><f t="normal" ref="E1" si="3">A1</f><v>2</v></c></row>"#,
        r#"<row r="2"><c r="B2"><f t="shared" si="0"/><v>5</v></c></row>"#,
    );
    let first = [
        normal("A1", "1+1"),
        CellFormula {
            range: range("B1:B3"),
            shared_index: Some(0),
            ..formula("B1", FormulaKind::Shared, "A1*2")
        },
        CellFormula {
            range: range("C1:C2"),
            ..formula("C1", FormulaKind::Array, "A1:A2*2")
        },
        CellFormula {
            range: range("D1:E2"),
            ..formula("D1", FormulaKind::DataTable, "")
        },
        CellFormula {
            range: range("E1:E1"),
            shared_index: Some(3),
            ..normal("E1", "A1")
        },
    ];
    let second = [CellFormula {
        shared_index: Some(0),
        ..formula("B2", FormulaKind::Shared, "")
    }];
    assert_eq!(
        formulas(body),
        vec![
            row(1, &["n:2", "n:4", "n:6", "n:8", "n:2"], &first),
            row(2, &["", "n:5"], &second),
        ]
    );
}

#[test]
fn a_cell_without_a_value_has_its_formula_also_right_of_the_last_value() {
    let body = concat!(
        r#"<row><c r="A1"><f>B1</f></c><c r="B1"><v>1</v></c>"#,
        r#"<c r="D1"><f>A1</f></c></row>"#,
    );
    assert_eq!(
        formulas(body),
        vec![row(
            1,
            &["", "n:1", "", ""],
            &[normal("A1", "B1"), normal("D1", "A1")]
        )]
    );
}

#[test]
fn a_cell_without_r_has_its_formula_where_it_stands() {
    let body = concat!(
        r#"<row r="3"><c r="B3"><v>1</v></c><c><f>B3</f></c></row>"#,
        "<row><c><f>B3+1</f></c></row>",
    );
    assert_eq!(
        formulas(body),
        vec![
            row(3, &["", "n:1", ""], &[normal("C3", "B3")]),
            row(4, &[""], &[normal("A4", "B3+1")]),
        ]
    );
}

#[test]
fn each_row_has_its_own_formulas() {
    let body = concat!(
        "<row><c><f>1</f></c></row>",
        "<row><c><v>2</v></c></row>",
        "<row/>",
        "<row><c><f>3</f></c></row>",
    );
    assert_eq!(
        formulas(body),
        vec![
            row(1, &[""], &[normal("A1", "1")]),
            row(2, &["n:2"], &[]),
            row(3, &[], &[]),
            row(4, &[""], &[normal("A4", "3")]),
        ]
    );
}

/// Asserts that `f`, an `f` element in `A1`, is read as a formula whose
/// text is `expected`.
fn text_of(f: &str, expected: &str) {
    assert_eq!(
        formulas(&format!("<row><c>{f}<v>7</v></c></row>")),
        vec![row(1, &["n:7"], &[normal("A1", expected)])],
        "{f}"
    );
}

#[test]
fn references_cdata_and_comments_make_one_text() {
    text_of(
        r#"<f>"x&amp;"&#38;<![CDATA[A1<B1]]>&#x41;<!-- c -->&lt;2</f>"#,
        "\"x&\"&A1<B1A<2",
    );
}

#[test]
fn the_escapes_of_the_text_are_undone() {
    text_of("<f>_x0041__x005F_x0042_</f>", "A_x0042_");
    text_of("<f>_x00<![CDATA[41]]>_&#95;x0042&#95;</f>", "AB");
}

#[test]
fn white_space_around_the_text_is_kept() {
    text_of("<f> A1 </f>", " A1 ");
    text_of("<f>\n</f>", "\n");
}

#[test]
fn an_empty_element_and_an_empty_text_are_an_empty_formula() {
    text_of("<f/>", "");
    text_of("<f></f>", "");
}

#[test]
fn a_strict_and_a_prefixed_worksheet_read_the_same_formulas() {
    for ns in [NS, STRICT_NS] {
        let sheet = format!(
            r#"<x:worksheet xmlns:x="{ns}"><x:sheetData><x:row><x:c><x:f t="array" ref="A1">1</x:f><x:v>1</x:v></x:c></x:row></x:sheetData></x:worksheet>"#
        );
        let expected: Vec<Found> = vec![row(
            1,
            &["n:1"],
            &[CellFormula {
                range: range("A1"),
                ..formula("A1", FormulaKind::Array, "1")
            }],
        )];
        assert_eq!(
            read_sheet(&sheet, 1_000, &ReadLimits::default()),
            (expected, vec![]),
            "{ns}"
        );
    }
}
