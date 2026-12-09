//! A value for a cell that a formula owns is refused by `finish` with
//! `WriteError::CellInFormula`: the cell of a shared formula that has the
//! `ref`, a cell of an array formula's `ref` other than its top-left cell,
//! and a cell of a data table's `ref`. A format alone is not refused, and
//! neither is a formula that gives no range.

use super::{SHEET, at, failure, package, part, sheet, text, zip};
use crate::sheet::SheetEdit;
use crate::tests::Sink;
use crate::{FormulaRange, PackageEdit, WriteError, WriteLimits};
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::MemorySpools;

const SYSTEM: DateSystem = DateSystem::Compatibility1900;

/// Writes the number 1 in `cell`.
fn put(edit: &mut SheetEdit, cell: &str) {
    let value = CellValue::Integer(1);
    let _ = edit.set_cell(at(cell), &value, None, SYSTEM).unwrap();
}

/// A sheet whose rows 2 to 4 have, in B2, the formula `f` and the cells
/// B3, C2 and C3.
fn with(f: &str) -> String {
    sheet(&format!(
        r#"<sheetData><row r="2"><c r="B2">{f}<v>1</v></c><c r="C2"><v>2</v></c></row><row r="3"><c r="B3"><f t="shared" si="0"/><v>3</v></c><c r="C3"/></row></sheetData>"#
    ))
}

/// The cell, the range and the kind of the refusal that `finish` gives.
fn refusal_of(xml: &str, act: impl FnOnce(&mut SheetEdit)) -> (String, String, FormulaRange) {
    match failure(xml, act) {
        WriteError::CellInFormula {
            cell,
            range,
            formula,
            ..
        } => (cell.to_string(), range.to_string(), formula),
        other => panic!("{other}"),
    }
}

const SHARED: &str = r#"<f t="shared" ref="B2:B4" si="0">A2</f>"#;
const ARRAY: &str = r#"<f t="array" ref="B2:C3">A2:B3</f>"#;
const TABLE: &str = r#"<f t="dataTable" ref="B2:C3" dt2D="1" r1="A1" r2="A2"/>"#;

#[test]
fn a_value_for_the_cell_of_a_shared_formula_that_has_the_ref_is_refused() {
    let got = refusal_of(&with(SHARED), |edit| put(edit, "B2"));
    assert_eq!(got, ("B2".into(), "B2:B4".into(), FormulaRange::Shared));
}

#[test]
fn the_refusal_names_the_part_of_the_worksheet_that_has_the_formula() {
    let plain = sheet(r#"<sheetData><row r="2"><c r="B2"><v>1</v></c></row></sheetData>"#);
    let owned = with(SHARED);
    let mut package = package(zip(&[&plain, &owned], &[]));
    let limits = WriteLimits::default();
    let second = part("/xl/worksheets/sheet2.xml");
    let mut diagnostics = Diagnostics::new();
    let mut sheet = SheetEdit::open(&mut package, &second, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    put(&mut sheet, "B2");
    let mut edit = PackageEdit::new(package);
    sheet.apply(&mut edit).unwrap();
    let written = edit.finish(
        Sink::default(),
        &mut MemorySpools,
        &limits,
        &mut diagnostics,
    );
    let error = written.err().unwrap();
    let WriteError::CellInFormula { part, cell, .. } = error else {
        panic!("{error}");
    };
    assert_eq!(
        (part.as_str(), cell.to_string().as_str()),
        ("/xl/worksheets/sheet2.xml", "B2")
    );
}

#[test]
fn a_shared_formulas_other_cells_and_its_format_are_not_refused() {
    let got = text(&with(SHARED), |edit| {
        put(edit, "B3");
        edit.set_cell_style(at("B2"), 4).unwrap();
    });
    let expected = with(r#"<f t="shared" ref="B2:B4" si="0">A2</f>"#)
        .replace(r#"<c r="B2">"#, r#"<c r="B2" s="4">"#)
        .replace(
            r#"<c r="B3"><f t="shared" si="0"/><v>3</v></c>"#,
            r#"<c r="B3"><v>1</v></c>"#,
        );
    assert_eq!(got, expected);
}

#[test]
fn a_value_inside_an_array_formulas_range_is_refused_except_in_its_top_left_cell() {
    for cell in ["C2", "B3", "C3"] {
        let got = refusal_of(&with(ARRAY), |edit| put(edit, cell));
        assert_eq!(
            got,
            (cell.into(), "B2:C3".into(), FormulaRange::Array),
            "{cell}"
        );
    }
    // The first cell in the order of the rows.
    let got = refusal_of(&with(ARRAY), |edit| {
        put(edit, "B3");
        put(edit, "C2");
    });
    assert_eq!(got.0, "C2");
    // The top-left cell, and cells outside the range, are written.
    let got = text(&with(ARRAY), |edit| {
        put(edit, "B2");
        put(edit, "D2");
        put(edit, "B4");
    });
    assert!(got.contains(r#"<c r="B2"><v>1</v></c><c r="C2"><v>2</v></c><c r="D2"><v>1</v></c>"#));
}

#[test]
fn a_value_inside_a_data_tables_range_is_refused_with_its_top_left_cell_too() {
    for cell in ["B2", "C2", "B3", "C3"] {
        let got = refusal_of(&with(TABLE), |edit| put(edit, cell));
        assert_eq!(
            got,
            (cell.into(), "B2:C3".into(), FormulaRange::DataTable),
            "{cell}"
        );
    }
    let got = text(&with(TABLE), |edit| put(edit, "D3"));
    assert!(got.contains(r#"<c r="D3"><v>1</v></c>"#));
}

#[test]
fn a_format_alone_is_not_refused_in_any_formula() {
    for f in [SHARED, ARRAY, TABLE] {
        let got = text(&with(f), |edit| {
            for cell in ["B2", "C2", "B3", "C3"] {
                edit.set_cell_style(at(cell), 2).unwrap();
            }
        });
        assert!(
            got.contains(&format!(r#"<c r="B2" s="2">{f}<v>1</v></c>"#)),
            "{f}"
        );
    }
}

#[test]
fn a_formula_that_gives_no_range_owns_nothing() {
    let cases = [
        // A `ref` that does not read as a range, or none.
        r#"<f t="array" ref="zz">A2</f>"#,
        r#"<f t="array">A2</f>"#,
        r#"<f t="dataTable"/>"#,
        // A shared formula that is not the first.
        r#"<f t="shared" si="0"/>"#,
        // A formula of the other types, with a `ref` or without.
        r#"<f ref="B2:C3">A2</f>"#,
        r#"<f t="normal" ref="B2:C3">A2</f>"#,
        "<f/>",
    ];
    for f in cases {
        let got = text(&with(f), |edit| {
            for cell in ["B2", "C2", "B3", "C3"] {
                put(edit, cell);
            }
        });
        assert!(got.contains(r#"<c r="C3"><v>1</v></c>"#), "{f}");
    }
}

#[test]
fn a_formula_in_a_row_with_no_cell_to_write_owns_the_cells_in_its_range_below() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:A3">B1</f><v>1</v></c></row><row r="2"/><row r="3"><c r="A3"/></row></sheetData>"#,
    );
    let got = refusal_of(&xml, |edit| put(edit, "A3"));
    assert_eq!(got, ("A3".into(), "A1:A3".into(), FormulaRange::Array));
}

#[test]
fn only_an_f_that_is_a_child_of_the_c_is_checked() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><f t="array" ref="A1:B2"/></is></c><c r="B1"><v>1</v></c></row></sheetData>"#,
    );
    let got = text(&xml, |edit| put(edit, "B1"));
    assert!(got.contains(r#"<c r="B1"><v>1</v></c>"#));
}

#[test]
fn a_formula_after_the_last_row_written_is_not_checked() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="A1"/></row><row r="2"><c r="A2"><f t="array" ref="A2:A4">B1</f></c></row></sheetData>"#,
    );
    let got = text(&xml, |edit| put(edit, "A1"));
    assert!(got.contains(r#"<c r="A1"><v>1</v></c>"#));
}

#[test]
fn the_message_names_the_cell_the_range_and_the_kind() {
    let cases = [
        (SHARED, "B2", "shared", "B2:B4"),
        (ARRAY, "C3", "array", "B2:C3"),
        (TABLE, "B2", "data table", "B2:C3"),
    ];
    for (f, cell, kind, range) in cases {
        let error = failure(&with(f), |edit| put(edit, cell));
        assert_eq!(
            error.to_string(),
            format!(
                "the cell {cell} of {SHEET} is in the {kind} formula of {range}, which owns its value"
            )
        );
    }
}
