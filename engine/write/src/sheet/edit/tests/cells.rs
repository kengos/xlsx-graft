//! `set_cell` and `set_cell_style` on the cells a part has: what each kind of
//! value is written as, what is kept of the cell it replaces (its `s` only),
//! the format alone, a later call over an earlier one, the cells written in
//! their place in a row, a value that is refused, and the prefix of the root.

use super::{at, run, sheet, text};
use crate::sheet::{CellValueReason, SheetError};
use std::num::NonZeroU32;
use xlsx_graft_cell::{
    CellValue, Date, DateSystem, ErrorValue, FormulaKind, FormulaResult, Written,
};

const SYSTEM: DateSystem = DateSystem::Compatibility1900;

/// A sheet whose only row has the cell A1 with what a cell can hold.
const FULL: &str = r#"<sheetData><row r="1" spans="1:2"><c r="A1" s="3" t="s" cm="1" vm="2" ph="1"><f>B1</f><v>0</v><is><t>old</t></is><extLst/></c><c r="B1"/></row></sheetData>"#;

/// The sheet with a row 1 of the cell A1 `cell` and the cell B1.
fn one(cell: &str) -> String {
    sheet(&format!(
        r#"<sheetData><row r="1">{cell}<c r="B1"/></row></sheetData>"#
    ))
}

#[test]
fn a_value_replaces_the_content_of_a_cell_and_keeps_only_its_s() {
    let got = text(&sheet(FULL), |edit| {
        let value = CellValue::Number(1.5);
        assert_eq!(
            edit.set_cell(at("A1"), &value, None, SYSTEM),
            Ok(Written::Whole)
        );
    });
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="A1" s="3"><v>1.5</v></c><c r="B1"/></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn the_attributes_of_other_namespaces_are_dropped_with_the_cm_vm_and_ph() {
    let xml = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:x="urn:x"><sheetData><row r="1"><c r="A1" x:a="1" s="2" t="b"><v>1</v></c></row></sheetData></worksheet>"#;
    let got = text(xml, |edit| {
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(7), None, SYSTEM)
            .unwrap();
    });
    assert!(got.contains(r#"<row r="1"><c r="A1" s="2"><v>7</v></c></row>"#));
}

#[test]
fn the_style_is_kept_removed_or_set() {
    let cases: [(Option<u32>, &str); 4] = [
        (None, r#"<c r="A1" s="3"><v>1</v></c>"#),
        (Some(0), r#"<c r="A1"><v>1</v></c>"#),
        (Some(7), r#"<c r="A1" s="7"><v>1</v></c>"#),
        (Some(3), r#"<c r="A1" s="3"><v>1</v></c>"#),
    ];
    for (style, cell) in cases {
        let got = text(&one(r#"<c r="A1" s="3"/>"#), |edit| {
            let _ = edit
                .set_cell(at("A1"), &CellValue::Integer(1), style, SYSTEM)
                .unwrap();
        });
        assert_eq!(got, one(cell), "{style:?}");
    }
    // A cell with no `s` has none to keep.
    let got = text(&one(r#"<c r="A1"/>"#), |edit| {
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(1), None, SYSTEM)
            .unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1"><v>1</v></c>"#));
}

#[test]
fn a_value_that_is_not_an_s_attribute_is_dropped_with_the_rest() {
    let got = text(&one(r#"<c r="A1" s="x"/>"#), |edit| {
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(1), None, SYSTEM)
            .unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1"><v>1</v></c>"#));
}

#[test]
fn an_s_with_spaces_around_its_number_is_kept_as_that_number() {
    let got = text(&one(r#"<c r="A1" s=" 2 "/>"#), |edit| {
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(1), None, SYSTEM)
            .unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1" s="2"><v>1</v></c>"#));
}

#[test]
fn each_kind_of_value_is_written_as_write_cell_writes_it() {
    let date = Date::from_iso("2024-01-01").unwrap();
    let cases = [
        (
            CellValue::String("hi"),
            r#"<c r="A1" t="inlineStr"><is><t>hi</t></is></c>"#,
        ),
        (CellValue::Number(-2.5), r#"<c r="A1"><v>-2.5</v></c>"#),
        (CellValue::Bool(true), r#"<c r="A1" t="b"><v>1</v></c>"#),
        (
            CellValue::Error(ErrorValue::DivZero),
            r#"<c r="A1" t="e"><v>#DIV/0!</v></c>"#,
        ),
        (CellValue::Empty, r#"<c r="A1"/>"#),
        (
            CellValue::SharedString(3),
            r#"<c r="A1" t="s"><v>3</v></c>"#,
        ),
        (CellValue::Date(date), r#"<c r="A1"><v>45292</v></c>"#),
    ];
    for (value, cell) in cases {
        let got = text(&one(r#"<c r="A1" t="s"><v>0</v></c>"#), |edit| {
            let _ = edit.set_cell(at("A1"), &value, None, SYSTEM).unwrap();
        });
        assert_eq!(got, one(cell), "{value:?}");
    }
}

#[test]
fn a_date_is_the_serial_of_the_date_system_given_with_the_call() {
    let date = CellValue::Date(Date::from_iso("2024-01-01").unwrap());
    for (system, serial) in [
        (DateSystem::Compatibility1900, "45292"),
        (DateSystem::Base1900, "45292"),
        (DateSystem::Base1904, "43830"),
    ] {
        let got = text(&one(r#"<c r="A1"/>"#), |edit| {
            let _ = edit.set_cell(at("A1"), &date, None, system).unwrap();
        });
        assert_eq!(got, one(&format!(r#"<c r="A1"><v>{serial}</v></c>"#)));
    }
}

#[test]
fn a_string_of_more_than_32767_code_units_is_cut_and_says_so() {
    let long = "é".repeat(32_768);
    let mut written = Vec::new();
    let got = text(&one(r#"<c r="A1"/>"#), |edit| {
        for value in [&long[..], "short"] {
            written.push(edit.set_cell(at("A1"), &CellValue::String(value), None, SYSTEM));
        }
        let value = CellValue::String(&long);
        written.push(edit.set_cell(at("B1"), &value, None, SYSTEM));
    });
    assert_eq!(
        written,
        [
            Ok(Written::Truncated),
            Ok(Written::Whole),
            Ok(Written::Truncated)
        ]
    );
    assert_eq!(got.matches('é').count(), 32_767);
}

#[test]
fn a_value_that_is_refused_changes_nothing() {
    let xml = one(r#"<c r="A1" s="2"/>"#);
    let day_before = CellValue::Date(Date::from_iso("1899-12-31").unwrap());
    let refused = [
        (CellValue::Number(f64::NAN), CellValueReason::NotFinite),
        (CellValue::Number(f64::INFINITY), CellValueReason::NotFinite),
        (
            CellValue::Integer((1 << 53) + 1),
            CellValueReason::InexactInteger,
        ),
        (day_before, CellValueReason::DateOutOfRange),
    ];
    // No call that succeeded: the part is not written again.
    let got = run(&xml, |edit| {
        for (value, reason) in &refused {
            let error = SheetError::CellValue {
                at: at("A1"),
                reason: *reason,
            };
            assert_eq!(edit.set_cell(at("A1"), value, Some(9), SYSTEM), Err(error));
        }
    });
    assert_eq!(got.sheet(), xml);
    // A call that succeeded before stays as it was.
    let got = text(&xml, |edit| {
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(1), Some(5), SYSTEM)
            .unwrap();
        let value = CellValue::Number(f64::NAN);
        assert!(edit.set_cell(at("A1"), &value, Some(9), SYSTEM).is_err());
    });
    assert_eq!(got, one(r#"<c r="A1" s="5"><v>1</v></c>"#));
}

#[test]
fn a_formula_is_written_with_its_f_and_a_dynamic_array_formula_also_with_its_cm() {
    let dynamic = CellValue::Formula {
        text: "_xlfn.SEQUENCE(5)",
        kind: FormulaKind::DynamicArray {
            last: at("A5"),
            metadata: NonZeroU32::MIN,
        },
        result: Some(FormulaResult::Number(1.0)),
    };
    let normal = CellValue::Formula {
        text: "SUM(A1:A5)",
        kind: FormulaKind::Normal,
        result: Some(FormulaResult::String("x")),
    };
    let got = text(&one(r#"<c r="A1" s="2"/>"#), |edit| {
        assert_eq!(
            edit.set_cell(at("A1"), &dynamic, None, SYSTEM),
            Ok(Written::Whole)
        );
        assert_eq!(
            edit.set_cell(at("B1"), &normal, Some(4), SYSTEM),
            Ok(Written::Whole)
        );
    });
    let expected = sheet(concat!(
        r#"<sheetData><row r="1"><c r="A1" s="2" cm="1"><f t="array" ref="A1:A5">_xlfn.SEQUENCE(5)</f><v>1</v></c>"#,
        r#"<c r="B1" s="4" t="str"><f>SUM(A1:A5)</f><v>x</v></c></row></sheetData>"#,
    ));
    assert_eq!(got, expected);
}

#[test]
fn an_array_formula_that_ends_above_or_to_the_left_of_its_cell_is_refused_and_changes_nothing() {
    let xml = one(r#"<c r="A1" s="2"/>"#);
    let value = CellValue::Formula {
        text: "f",
        kind: FormulaKind::Array { last: at("B2") },
        result: None,
    };
    let got = run(&xml, |edit| {
        let error = SheetError::CellValue {
            at: at("C3"),
            reason: CellValueReason::ArrayRange,
        };
        assert_eq!(edit.set_cell(at("C3"), &value, None, SYSTEM), Err(error));
    });
    assert_eq!(got.sheet(), xml);
}

#[test]
fn the_message_of_a_refused_value_names_the_cell_and_the_reason() {
    let error = SheetError::CellValue {
        at: at("C3"),
        reason: CellValueReason::InexactInteger,
    };
    assert_eq!(
        error.to_string(),
        "the value of the cell C3 is refused: the integer is past 2^53"
    );
    for (reason, message) in [
        (CellValueReason::NotFinite, "the number is not finite"),
        (
            CellValueReason::DateOutOfRange,
            "the date or time has no serial date-time in the date system",
        ),
        (
            CellValueReason::ArrayRange,
            "the last cell of the array formula is above or to the left of the cell the formula is written in",
        ),
    ] {
        assert_eq!(reason.to_string(), message);
    }
}

#[test]
fn the_format_alone_changes_the_s_and_nothing_else_of_the_cell() {
    let cell = r#"<c r="A1" s="1" t="s" cm="1"><f>B1</f><v>0</v></c>"#;
    let cases = [
        (5, r#"<c r="A1" s="5" t="s" cm="1"><f>B1</f><v>0</v></c>"#),
        (0, r#"<c r="A1" t="s" cm="1"><f>B1</f><v>0</v></c>"#),
    ];
    for (style, expected) in cases {
        let got = text(&one(cell), |edit| {
            edit.set_cell_style(at("A1"), style).unwrap();
        });
        assert_eq!(got, one(expected), "{style}");
    }
    let got = text(&one(r#"<c r="A1" t="b"><v>1</v></c>"#), |edit| {
        edit.set_cell_style(at("A1"), 4).unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1" t="b" s="4"><v>1</v></c>"#));
    let got = text(&one(r#"<c r="A1" s="2"/>"#), |edit| {
        edit.set_cell_style(at("A1"), 4).unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1" s="4"/>"#));
    // A cell with children.
    let got = text(&one(r#"<c r="A1"></c>"#), |edit| {
        edit.set_cell_style(at("A1"), 4).unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1" s="4"></c>"#));
}

#[test]
fn a_cell_the_part_lacks_is_written_with_the_format_alone() {
    let xml = sheet(r#"<sheetData><row r="1"><c r="A1"/></row></sheetData>"#);
    let got = text(&xml, |edit| {
        edit.set_cell_style(at("B1"), 6).unwrap();
        edit.set_cell_style(at("C1"), 0).unwrap();
    });
    let expected =
        sheet(r#"<sheetData><row r="1"><c r="A1"/><c r="B1" s="6"/><c r="C1"/></row></sheetData>"#);
    assert_eq!(got, expected);
}

#[test]
fn a_later_call_for_a_cell_overrides_the_earlier_ones_and_keeps_its_format_when_none_is_given() {
    let one_cell = |act: fn(&mut crate::sheet::SheetEdit)| text(&one(r#"<c r="A1" s="3"/>"#), act);
    // A value, then a format: the value stays.
    let got = one_cell(|edit| {
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(1), Some(2), SYSTEM)
            .unwrap();
        edit.set_cell_style(at("A1"), 9).unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1" s="9"><v>1</v></c>"#));
    // A format, then a value with no format: the format of the first call.
    let got = one_cell(|edit| {
        edit.set_cell_style(at("A1"), 9).unwrap();
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(2), None, SYSTEM)
            .unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1" s="9"><v>2</v></c>"#));
    // A format 0, then a value with no format: no `s`.
    let got = one_cell(|edit| {
        edit.set_cell_style(at("A1"), 0).unwrap();
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(2), None, SYSTEM)
            .unwrap();
    });
    assert_eq!(got, one(r#"<c r="A1"><v>2</v></c>"#));
    // A value, then another with no format: the part's `s`; with one: its.
    let got = one_cell(|edit| {
        for (value, style) in [(1, None), (2, None)] {
            let value = CellValue::Integer(value);
            let _ = edit.set_cell(at("A1"), &value, style, SYSTEM).unwrap();
        }
    });
    assert_eq!(got, one(r#"<c r="A1" s="3"><v>2</v></c>"#));
    let got = one_cell(|edit| {
        for (value, style) in [(1, Some(4)), (2, None), (3, Some(0))] {
            let value = CellValue::Integer(value);
            let _ = edit.set_cell(at("A1"), &value, style, SYSTEM).unwrap();
        }
        let _ = edit
            .set_cell(at("B1"), &CellValue::Integer(1), Some(6), SYSTEM)
            .unwrap();
        let _ = edit
            .set_cell(at("B1"), &CellValue::Integer(2), None, SYSTEM)
            .unwrap();
    });
    assert_eq!(
        got,
        one(r#"<c r="A1"><v>3</v></c>"#)
            .replace(r#"<c r="B1"/>"#, r#"<c r="B1" s="6"><v>2</v></c>"#)
    );
}

#[test]
fn a_root_with_a_prefix_gets_the_cells_with_the_prefix() {
    let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let xml = format!(
        r#"<x:worksheet xmlns:x="{ns}"><x:sheetData><x:row r="1"><x:c r="A1"/></x:row></x:sheetData></x:worksheet>"#
    );
    let got = text(&xml, |edit| {
        let _ = edit
            .set_cell(at("A1"), &CellValue::String("a"), None, SYSTEM)
            .unwrap();
        let _ = edit
            .set_cell(at("B1"), &CellValue::Bool(false), Some(2), SYSTEM)
            .unwrap();
        edit.set_cell_style(at("C1"), 3).unwrap();
        let _ = edit
            .set_cell(at("A2"), &CellValue::Integer(5), None, SYSTEM)
            .unwrap();
        edit.set_cell_style(at("B2"), 4).unwrap();
    });
    let expected = format!(
        r#"<x:worksheet xmlns:x="{ns}"><x:sheetData><x:row r="1"><x:c r="A1" t="inlineStr"><x:is><x:t>a</x:t></x:is></x:c><x:c r="B1" s="2" t="b"><x:v>0</x:v></x:c><x:c r="C1" s="3"/></x:row><x:row r="2"><x:c r="A2"><x:v>5</x:v></x:c><x:c r="B2" s="4"/></x:row></x:sheetData></x:worksheet>"#
    );
    assert_eq!(got, expected);
    // A part with no `sheetData`.
    let xml = format!(r#"<x:worksheet xmlns:x="{ns}"><x:pageMargins/></x:worksheet>"#);
    let got = text(&xml, |edit| {
        let _ = edit
            .set_cell(at("A1"), &CellValue::Integer(5), None, SYSTEM)
            .unwrap();
    });
    let expected = format!(
        r#"<x:worksheet xmlns:x="{ns}"><x:sheetData><x:row r="1"><x:c r="A1"><x:v>5</x:v></x:c></x:row></x:sheetData><x:pageMargins/></x:worksheet>"#
    );
    assert_eq!(got, expected);
}
