//! What a formula is read as when an attribute or what it holds cannot be
//! taken as it stands: every formula of a row is still there.

use super::{
    Found, NS, ReadLimits, formula, formulas, ignoring_worksheet, normal, range, read_sheet, row,
    without_text, worksheet,
};
use crate::tests::rows::{briefs, on_sheet};
use crate::{CellFormula, FormulaKind};

/// The one formula of `A1` that `f`, an `f` element, is read as.
fn formula_of(f: &str) -> CellFormula {
    let rows = formulas(&format!("<row><c>{f}</c></row>"));
    let found = rows[0].2.clone();
    assert_eq!(rows, vec![row(1, &[""], &found)], "{f}");
    assert_eq!(found.len(), 1, "{f}");
    found[0].clone()
}

#[test]
fn a_t_that_is_not_one_of_its_values_is_unknown_and_keeps_the_text() {
    for t in [
        "Shared",
        "datatable",
        " shared",
        "shared ",
        "",
        "x",
        "_x0061_rray",
    ] {
        assert_eq!(
            formula_of(&format!(r#"<f t="{t}">A1</f>"#)),
            formula("A1", FormulaKind::Unknown, "A1"),
            "{t:?}"
        );
    }
}

#[test]
fn a_t_that_cannot_be_decoded_is_refused_by_the_xml_reader() {
    let sheet = worksheet(r#"<row><c><f t="&none;">A1</f></c></row>"#);
    let (rows, seen) = read_sheet(&sheet, 1_000, &ReadLimits::default());
    assert_eq!(
        (rows, briefs(&seen)),
        (vec![], vec![on_sheet("xml_malformed")])
    );
}

#[test]
fn a_t_written_with_a_reference_is_the_value_it_stands_for() {
    assert_eq!(
        formula_of(r#"<f t="&#115;hared">A1</f>"#),
        formula("A1", FormulaKind::Shared, "A1")
    );
}

#[test]
fn an_attribute_with_a_prefix_is_not_read() {
    let f = r#"<f xmlns:o="urn:o" o:t="array" o:si="1" o:ref="A1">A1</f>"#;
    assert_eq!(formula_of(f), normal("A1", "A1"));
}

#[test]
fn an_si_that_is_not_an_unsigned_int_is_none() {
    for (si, expected) in [
        ("0", Some(0)),
        (" 7 ", Some(7)),
        ("4294967295", Some(4_294_967_295)),
        ("4294967296", None),
        ("-1", None),
        ("", None),
        ("x", None),
    ] {
        assert_eq!(
            formula_of(&format!(r#"<f si="{si}">1</f>"#)),
            CellFormula {
                shared_index: expected,
                ..normal("A1", "1")
            },
            "{si:?}"
        );
    }
}

#[test]
fn a_ref_that_is_not_a_range_is_none() {
    for (written, expected) in [
        ("B2:A1", range("A1:B2")),
        ("XFD1048576", range("XFD1048576")),
        ("XFE1", None),
        ("A1:B2:C3", None),
        ("", None),
    ] {
        assert_eq!(
            formula_of(&format!(r#"<f t="array" ref="{written}">1</f>"#)),
            CellFormula {
                range: expected,
                ..formula("A1", FormulaKind::Array, "1")
            },
            "{written:?}"
        );
    }
}

#[test]
fn an_element_inside_leaves_no_text() {
    for inside in [
        "1<x/>2",
        "<x><y>1</y></x>",
        "<x></x>3",
        r#"<o:x xmlns:o="urn:o">1</o:x>"#,
        r#"<x xmlns=""/>"#,
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"/>"#,
        r#"1<f t="shared"/>2"#,
    ] {
        let body = format!("<row><c><f>{inside}</f></c><c><f>B</f></c></row>");
        assert_eq!(
            formulas(&body),
            vec![row(1, &["", ""], &[without_text("A1"), normal("B1", "B")])],
            "{inside}"
        );
    }
}

/// What is read of the sheet `ignoring_worksheet` makes of `body`.
fn ignoring(body: &str) -> (Vec<Found>, crate::tests::Seen) {
    read_sheet(&ignoring_worksheet(body), 1_000, &ReadLimits::default())
}

#[test]
fn an_element_of_an_ignorable_namespace_is_passed_over_with_what_it_holds() {
    let body = "<row><c><f>1<o:x>9<o:y/>8<z>7</z></o:x>2<o:z/>3</f></c></row>";
    assert_eq!(
        ignoring(body),
        (vec![row(1, &[""], &[normal("A1", "123")])], vec![])
    );
}

#[test]
fn an_element_not_ignorable_leaves_no_text_also_beside_ignorable_ones() {
    let body = "<row><c><f>1<x><o:x/></x><o:x/>2</f></c></row>";
    assert_eq!(
        ignoring(body),
        (vec![row(1, &[""], &[without_text("A1")])], vec![])
    );
}

#[test]
fn an_element_of_the_worksheets_namespace_leaves_no_text_also_when_named_ignorable() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let sheet = format!(
        r#"<worksheet xmlns="{NS}" xmlns:mc="{mc}" xmlns:s="{NS}" mc:Ignorable="s"><sheetData><row><c><f>1<s:x/>2</f></c></row></sheetData></worksheet>"#
    );
    assert_eq!(
        read_sheet(&sheet, 1_000, &ReadLimits::default()),
        (vec![row(1, &[""], &[without_text("A1")])], vec![])
    );
}

#[test]
fn a_namespace_named_ignorable_on_the_cell_counts_inside_it_alone() {
    let body = concat!(
        r#"<row xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:p="urn:p">"#,
        r#"<c mc:Ignorable="p"><f>1<p:x/>2</f></c><c><f>1<p:x/>2</f></c></row>"#,
    );
    assert_eq!(
        formulas(body),
        vec![row(1, &["", ""], &[normal("A1", "12"), without_text("B1")])]
    );
}

#[test]
fn the_mc_ignorable_of_the_formula_itself_is_not_read() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let f = format!(r#"<f xmlns:mc="{mc}" xmlns:p="urn:p" mc:Ignorable="p">1<p:x/></f>"#);
    assert_eq!(formula_of(&f), without_text("A1"));
    // A prefix that is not declared is no problem either.
    let f = format!(r#"<f xmlns:mc="{mc}" mc:Ignorable="zz">1</f>"#);
    assert_eq!(formula_of(&f), normal("A1", "1"));
}

#[test]
fn an_f_inside_the_ext_lst_of_a_cell_is_not_a_formula_of_the_cell() {
    let body = "<row><c><v>1</v><extLst><f>1</f></extLst></c></row>";
    assert_eq!(formulas(body), vec![row(1, &["n:1"], &[])]);
}
