//! Tests for a formula cell: the `<f>` and the `<v>` written, the `t` of
//! each kind of result, `cm` and `ref`, the escapes of the formula and of a
//! string result, the cut of a long result, and what is refused before
//! anything is written.

use crate::encode::tests::Short;
use crate::encode::{EncodedCell, Written, write_cell};
use crate::{CellError, CellRef, CellValue, DateSystem, ErrorValue, FormulaKind, FormulaResult};
use std::num::NonZeroU32;

/// The cell at `column` and `row`.
fn at(column: u16, row: u32) -> CellRef {
    CellRef::new(column, row).unwrap()
}

/// `value` written as the cell `cell` with `style`, and whether it was
/// whole.
fn formula_in(
    cell: CellRef,
    style: Option<u32>,
    value: &CellValue<'_>,
) -> Result<(String, Written), CellError> {
    let mut out = Vec::new();
    let written = write_cell(&mut out, cell, style, value, DateSystem::Base1900)?;
    Ok((String::from_utf8(out).unwrap(), written))
}

/// The formula `text` of `kind` with `result`, written as A1.
fn cell(text: &str, kind: FormulaKind, result: Option<FormulaResult<'_>>) -> String {
    let value = CellValue::Formula { text, kind, result };
    formula_in(at(1, 1), None, &value).unwrap().0
}

fn one() -> NonZeroU32 {
    NonZeroU32::new(1).unwrap()
}

#[test]
fn a_formula_with_no_result_has_no_v_and_no_t() {
    assert_eq!(
        cell("SUM(B1:B2)", FormulaKind::Normal, None),
        r#"<c r="A1"><f>SUM(B1:B2)</f></c>"#
    );
    assert_eq!(
        cell("", FormulaKind::Normal, None),
        r#"<c r="A1"><f></f></c>"#
    );
}

#[test]
fn each_kind_of_result_has_its_t() {
    let normal = FormulaKind::Normal;
    let cases = [
        (
            FormulaResult::Number(2.5),
            r#"<c r="A1"><f>f</f><v>2.5</v></c>"#,
        ),
        (
            FormulaResult::String("a"),
            r#"<c r="A1" t="str"><f>f</f><v>a</v></c>"#,
        ),
        (
            FormulaResult::String(""),
            r#"<c r="A1" t="str"><f>f</f><v></v></c>"#,
        ),
        (
            FormulaResult::Bool(true),
            r#"<c r="A1" t="b"><f>f</f><v>1</v></c>"#,
        ),
        (
            FormulaResult::Bool(false),
            r#"<c r="A1" t="b"><f>f</f><v>0</v></c>"#,
        ),
        (
            FormulaResult::Error(ErrorValue::DivZero),
            r##"<c r="A1" t="e"><f>f</f><v>#DIV/0!</v></c>"##,
        ),
    ];
    for (result, expected) in cases {
        assert_eq!(cell("f", normal, Some(result)), expected);
    }
}

#[test]
fn the_style_comes_before_the_t_and_the_cm_after_it() {
    let value = CellValue::Formula {
        text: "f",
        kind: FormulaKind::DynamicArray {
            last: at(1, 1),
            metadata: one(),
        },
        result: Some(FormulaResult::String("a")),
    };
    assert_eq!(
        formula_in(at(1, 1), Some(4), &value).unwrap().0,
        r#"<c r="A1" s="4" t="str" cm="1"><f t="array" ref="A1">f</f><v>a</v></c>"#
    );
}

#[test]
fn an_array_formula_has_a_ref_and_no_cm() {
    let array = |last| FormulaKind::Array { last };
    assert_eq!(
        cell("f", array(at(1, 1)), None),
        r#"<c r="A1"><f t="array" ref="A1">f</f></c>"#
    );
    assert_eq!(
        cell("f", array(at(3, 3)), Some(FormulaResult::Number(1.0))),
        r#"<c r="A1"><f t="array" ref="A1:C3">f</f><v>1</v></c>"#
    );
    let value = CellValue::Formula {
        text: "f",
        kind: array(at(2, 5)),
        result: None,
    };
    // The same row and column as the cell, and one past it in each.
    assert_eq!(
        formula_in(at(2, 2), None, &value).unwrap().0,
        r#"<c r="B2"><f t="array" ref="B2:B5">f</f></c>"#
    );
}

#[test]
fn a_dynamic_array_formula_has_the_cm_and_a_ref() {
    let kind = FormulaKind::DynamicArray {
        last: at(3, 4),
        metadata: NonZeroU32::new(7).unwrap(),
    };
    assert_eq!(
        cell("f", kind, None),
        r#"<c r="A1" cm="7"><f t="array" ref="A1:C4">f</f></c>"#
    );
    assert_eq!(
        cell("f", kind, Some(FormulaResult::Bool(true))),
        r#"<c r="A1" t="b" cm="7"><f t="array" ref="A1:C4">f</f><v>1</v></c>"#
    );
}

#[test]
fn the_dynamic_array_cell_of_dynamic_array_xlsx_is_written_as_excel_wrote_it() {
    let kind = FormulaKind::DynamicArray {
        last: at(1, 5),
        metadata: one(),
    };
    assert_eq!(
        cell("_xlfn.SEQUENCE(5)", kind, Some(FormulaResult::Number(1.0))),
        r#"<c r="A1" cm="1"><f t="array" ref="A1:A5">_xlfn.SEQUENCE(5)</f><v>1</v></c>"#
    );
    assert_eq!(
        cell(
            "_xlfn.SEQUENCE(5)",
            kind,
            Some(FormulaResult::Error(ErrorValue::DivZero))
        ),
        r##"<c r="A1" t="e" cm="1"><f t="array" ref="A1:A5">_xlfn.SEQUENCE(5)</f><v>#DIV/0!</v></c>"##
    );
}

#[test]
fn the_formula_and_a_string_result_are_escaped_as_a_string_then_as_xml() {
    let value = CellValue::Formula {
        text: "IF(A1<2&B1,\"_x0041_\",\u{1})",
        kind: FormulaKind::Normal,
        result: Some(FormulaResult::String("a_x0041_<&>\r\u{2}")),
    };
    assert_eq!(
        formula_in(at(1, 1), None, &value).unwrap().0,
        concat!(
            r#"<c r="A1" t="str"><f>IF(A1&lt;2&amp;B1,"_x005F_x0041_",_x0001_)</f>"#,
            "<v>a_x005F_x0041_&lt;&amp;&gt;&#13;_x0002_</v></c>"
        )
    );
}

#[test]
fn a_string_result_is_cut_at_32767_units_and_the_formula_is_not() {
    let long = "é".repeat(32_768);
    let value = CellValue::Formula {
        text: &long,
        kind: FormulaKind::Normal,
        result: Some(FormulaResult::String(&long)),
    };
    let (xml, written) = formula_in(at(1, 1), None, &value).unwrap();
    assert_eq!(written, Written::Truncated);
    assert_eq!(xml.matches('é').count(), 32_768 + 32_767);
    let whole = CellValue::Formula {
        text: "f",
        kind: FormulaKind::Normal,
        result: Some(FormulaResult::String("é")),
    };
    assert_eq!(
        formula_in(at(1, 1), None, &whole).unwrap().1,
        Written::Whole
    );
}

#[test]
fn a_result_a_cell_cannot_hold_is_refused_and_nothing_is_written() {
    let value = CellValue::Formula {
        text: "f",
        kind: FormulaKind::Normal,
        result: Some(FormulaResult::Number(f64::NAN)),
    };
    let mut out = Vec::new();
    let error = write_cell(&mut out, at(1, 1), None, &value, DateSystem::Base1900);
    assert!(matches!(error, Err(CellError::NotFinite)));
    assert!(out.is_empty());
}

#[test]
fn an_array_formula_whose_last_cell_is_above_or_to_the_left_of_the_cell_is_refused() {
    let cell = at(3, 3);
    for last in [at(2, 3), at(3, 2), at(1, 1), at(2, 9), at(9, 2)] {
        for kind in [
            FormulaKind::Array { last },
            FormulaKind::DynamicArray {
                last,
                metadata: one(),
            },
        ] {
            let value = CellValue::Formula {
                text: "f",
                kind,
                result: Some(FormulaResult::String("a")),
            };
            let mut out = Vec::new();
            let error = write_cell(&mut out, cell, None, &value, DateSystem::Base1900);
            assert!(matches!(error, Err(CellError::ArrayRange)), "{last}");
            assert!(out.is_empty());
        }
    }
    // The cell itself, and a cell after it in the row or the column.
    for last in [at(3, 3), at(4, 3), at(3, 4)] {
        let value = CellValue::Formula {
            text: "f",
            kind: FormulaKind::Array { last },
            result: None,
        };
        assert!(formula_in(cell, None, &value).is_ok(), "{last}");
    }
}

#[test]
fn every_element_is_written_with_the_prefix() {
    let value = CellValue::Formula {
        text: "f",
        kind: FormulaKind::DynamicArray {
            last: at(1, 1),
            metadata: one(),
        },
        result: Some(FormulaResult::String("b")),
    };
    let (held, _) = EncodedCell::new(&value, at(1, 1), DateSystem::Base1900).unwrap();
    let mut out = Vec::new();
    held.write(&mut out, at(1, 1), None, "x:").unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        r#"<x:c r="A1" t="str" cm="1"><x:f t="array" ref="A1">f</x:f><x:v>b</x:v></x:c>"#
    );
}

#[test]
fn a_failing_writer_is_an_error_at_every_length() {
    let value = CellValue::Formula {
        text: "f",
        kind: FormulaKind::Array { last: at(2, 2) },
        result: Some(FormulaResult::Number(1.0)),
    };
    let (held, _) = EncodedCell::new(&value, at(1, 1), DateSystem::Base1900).unwrap();
    let whole = cell(
        "f",
        FormulaKind::Array { last: at(2, 2) },
        Some(FormulaResult::Number(1.0)),
    );
    for room in 0..whole.len() {
        let mut out = Short { room };
        assert!(held.write(&mut out, at(1, 1), None, "").is_err(), "{room}");
    }
}
