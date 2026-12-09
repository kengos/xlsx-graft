//! `SheetEdit::clear_merged_values`: the cells of a merged range other than
//! its top-left one lose their value and formula (and the `t`, `cm`, `vm` and
//! `ph` with them) and keep their `s`, no cell or row is added, a range that
//! is not merged is refused, a cell a formula owns is refused by `apply`, the
//! calls for the same cell before and after, and the `spans`, the `dimension`
//! and the rows after the range, all written as they were.

use super::{at, failure, open, r, refusal, sheet, text};
use crate::sheet::{SheetEdit, SheetError};
use crate::{FormulaRange, WriteError};
use xlsx_graft_cell::{CellValue, DateSystem};

const SYSTEM: DateSystem = DateSystem::Compatibility1900;

/// A sheet whose rows 1 and 2 have cells with what a cell can hold, and
/// whose range A1:C2 is merged.
fn merged() -> String {
    sheet(&format!(
        r#"<sheetData><row r="1" spans="1:3"><c r="A1" s="2" t="s"><v>0</v></c><c r="B1" s="3" t="s" cm="1" vm="2" ph="1"><f>A1</f><v>1</v><is><t>x</t></is></c><c r="C1" s="4"><v>5</v></c></row><row r="2"><c r="A2"><v>1</v></c><c r="B2" s="5"/></row></sheetData>{MERGE}"#
    ))
}

const MERGE: &str = r#"<mergeCells count="1"><mergeCell ref="A1:C2"/></mergeCells>"#;

/// The cells of rows 1 and 2 of `merged()` with A1:C2 cleared.
const CLEARED: &str = r#"<sheetData><row r="1" spans="1:3"><c r="A1" s="2" t="s"><v>0</v></c><c r="B1" s="3"/><c r="C1" s="4"/></row><row r="2"><c r="A2"/><c r="B2" s="5"/></row></sheetData>"#;

/// Writes the number 7 in `cell` with the format `style`.
fn put(edit: &mut SheetEdit, cell: &str, style: Option<u32>) {
    let value = CellValue::Integer(7);
    let _ = edit.set_cell(at(cell), &value, style, SYSTEM).unwrap();
}

#[test]
fn the_values_and_formulas_of_a_merged_range_are_cleared_and_the_s_stays() {
    let got = text(&merged(), |edit| {
        edit.clear_merged_values(r("A1:C2")).unwrap();
    });
    assert_eq!(got, sheet(&format!("{CLEARED}{MERGE}")));
}

#[test]
fn the_top_left_cell_is_not_touched_whatever_it_holds() {
    let xml = sheet(
        r#"<sheetData><row r="5"><c r="D5" t="s" s="1"><f>A1</f><v>0</v></c><c r="E5"><v>2</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="D5:E6"/></mergeCells>"#,
    );
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("D5:E6")).unwrap();
    });
    assert_eq!(
        got,
        xml.replace(r#"<c r="E5"><v>2</v></c>"#, r#"<c r="E5"/>"#)
    );
}

#[test]
fn a_cell_or_a_row_the_part_lacks_is_not_added() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="A1"/><c r="C1" s="2"><v>1</v></c></row><row r="3"><c r="B3"><v>1</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="A1:D4"/></mergeCells>"#,
    );
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("A1:D4")).unwrap();
    });
    let expected = xml
        .replace(r#"<c r="C1" s="2"><v>1</v></c>"#, r#"<c r="C1" s="2"/>"#)
        .replace(r#"<c r="B3"><v>1</v></c>"#, r#"<c r="B3"/>"#);
    assert_eq!(got, expected);
}

#[test]
fn a_range_the_sheet_merges_now_is_cleared_and_any_other_is_not() {
    // Corners that are not the merged range's, one cell, and a range that is
    // not merged at all.
    for range in ["A1:B2", "A1:D2", "B1:C2", "A1:A1", "E5:F6"] {
        let mut edit = open(&merged());
        let error = edit.clear_merged_values(r(range)).unwrap_err();
        assert_eq!(error, SheetError::MergeMissing { range: r(range) });
        let message = format!("the range {} is not merged", r(range));
        assert_eq!(error.to_string(), message);
    }
    // A range that `unmerge` removed.
    let mut edit = open(&merged());
    edit.unmerge(r("A1:C2")).unwrap();
    let result = edit.clear_merged_values(r("A1:C2"));
    assert_eq!(result, Err(SheetError::MergeMissing { range: r("A1:C2") }));
    // A range that `merge` added, and the corners given in the other order.
    let got = text(&merged(), |edit| {
        edit.merge(r("A5:B6")).unwrap();
        edit.clear_merged_values(r("B6:A5")).unwrap();
        edit.clear_merged_values(r("C2:A1")).unwrap();
    });
    assert!(got.contains(CLEARED));
}

#[test]
fn a_refused_call_changes_nothing() {
    let xml = merged();
    let got = text(&xml, |edit| {
        assert!(edit.clear_merged_values(r("A1:B2")).is_err());
    });
    assert_eq!(got, xml);
}

#[test]
fn a_clear_stays_after_the_range_is_unmerged() {
    let got = text(&merged(), |edit| {
        edit.clear_merged_values(r("A1:C2")).unwrap();
        edit.unmerge(r("A1:C2")).unwrap();
    });
    assert_eq!(got, sheet(CLEARED));
}

#[test]
fn the_same_range_cleared_twice_and_ranges_that_overlap_clear_the_cells_of_each_range() {
    let twice = text(&merged(), |edit| {
        edit.clear_merged_values(r("A1:C2")).unwrap();
        edit.clear_merged_values(r("A1:C2")).unwrap();
    });
    assert_eq!(twice, sheet(&format!("{CLEARED}{MERGE}")));
    // B1 is a cell the first range clears and the top-left cell of the
    // second, so it is cleared.
    let got = text(&merged(), |edit| {
        edit.unmerge(r("A1:C2")).unwrap();
        edit.merge(r("A1:B2")).unwrap();
        edit.clear_merged_values(r("A1:B2")).unwrap();
        edit.unmerge(r("A1:B2")).unwrap();
        edit.merge(r("B1:C2")).unwrap();
        edit.clear_merged_values(r("B1:C2")).unwrap();
    });
    assert!(got.contains(CLEARED), "{got}");
}

#[test]
fn the_cells_of_a_cleared_range_that_are_out_of_order_in_their_row_are_written_as_they_are() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="C1"><v>1</v></c><c r="B1"><v>2</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="A1:C1"/></mergeCells>"#,
    );
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("A1:C1")).unwrap();
    });
    assert_eq!(
        got,
        xml.replace(r#"<c r="C1"><v>1</v></c>"#, r#"<c r="C1"/>"#)
    );
}

#[test]
fn a_root_with_a_prefix_gets_the_cleared_cells_with_the_prefix() {
    let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let xml = format!(
        r#"<x:worksheet xmlns:x="{ns}"><x:sheetData><x:row r="1"><x:c r="A1"/><x:c r="B1" s="2" t="b"><x:v>1</x:v></x:c></x:row></x:sheetData><x:mergeCells count="1"><x:mergeCell ref="A1:B1"/></x:mergeCells></x:worksheet>"#
    );
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("A1:B1")).unwrap();
    });
    assert_eq!(
        got,
        xml.replace(
            r#"<x:c r="B1" s="2" t="b"><x:v>1</x:v></x:c>"#,
            r#"<x:c r="B1" s="2"/>"#
        )
    );
}

#[test]
fn an_s_that_is_not_a_number_is_dropped_and_one_with_spaces_is_read() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="A1"/><c r="B1" s="x"><v>1</v></c><c r="C1" s=" 2 "><v>1</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="A1:C1"/></mergeCells>"#,
    );
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("A1:C1")).unwrap();
    });
    assert!(
        got.contains(r#"<c r="A1"/><c r="B1"/><c r="C1" s="2"/>"#),
        "{got}"
    );
}

#[test]
fn rows_after_the_last_row_of_the_range_and_the_cells_after_it_are_written_as_they_were() {
    let odd =
        r#"<row r="9"  customFormat="1" ><c r="A9" t="s"><v>0</v></c><c r="B9"><v>1</v></c></row>"#;
    let xml = sheet(&format!(
        r#"<sheetData><row r="1"><c r="A1"/><c r="B1"><v>1</v></c><c r="C1"><v>2</v></c></row>{odd}</sheetData><mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#
    ));
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("A1:B1")).unwrap();
    });
    assert!(
        got.contains(r#"<c r="B1"/><c r="C1"><v>2</v></c></row>"#),
        "{got}"
    );
    assert!(got.contains(odd));
}

#[test]
fn the_spans_of_a_row_stay_and_a_clear_does_not_edit_the_dimension() {
    // A `dimension` after `sheetData` is refused when it is edited; a clear
    // does not edit it.
    let xml = sheet(
        r#"<sheetData><row r="1" spans="1:2"><c r="A1"/><c r="B1"><v>1</v></c></row></sheetData><dimension ref="A1"/><mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#,
    );
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("A1:B1")).unwrap();
    });
    assert_eq!(
        got,
        xml.replace(r#"<c r="B1"><v>1</v></c>"#, r#"<c r="B1"/>"#)
    );
    // Writing C1 makes the edit widen `dimension`, so the part is refused.
    let got = refusal(&xml, |edit| {
        edit.clear_merged_values(r("A1:B1")).unwrap();
        put(edit, "C1", None);
    });
    assert!(got.starts_with("xml_schema_invalid"), "{got}");
}

#[test]
fn the_dimension_is_widened_to_the_cells_written_alone() {
    let xml = sheet(
        r#"<dimension ref="A1:B2"/><sheetData><row r="1"><c r="A1"/><c r="B1"><v>1</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="A1:B8"/></mergeCells>"#,
    );
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("A1:B8")).unwrap();
    });
    assert!(got.contains(r#"<dimension ref="A1:B2"/>"#));
    let got = text(&xml, |edit| {
        edit.clear_merged_values(r("A1:B8")).unwrap();
        put(edit, "C2", None);
    });
    assert!(got.contains(r#"<dimension ref="A1:C2"/>"#));
}

#[test]
fn an_empty_sheetdata_and_a_part_with_none_are_not_changed_by_a_clear() {
    for xml in [
        sheet(r#"<sheetData/><mergeCells count="1"><mergeCell ref="A1:B2"/></mergeCells>"#),
        sheet(r#"<mergeCells count="1"><mergeCell ref="A1:B2"/></mergeCells>"#),
    ] {
        let got = text(&xml, |edit| {
            edit.clear_merged_values(r("A1:B2")).unwrap();
        });
        assert_eq!(got, xml);
    }
}

#[test]
fn a_value_written_before_the_clear_is_cleared_and_keeps_its_format() {
    let got = text(&merged(), |edit| {
        // In a cell the part has, with a format, with none (the part's `s`
        // stays), in a cell the part lacks, and at the top-left cell.
        put(edit, "B1", Some(7));
        put(edit, "C1", None);
        put(edit, "C2", Some(8));
        put(edit, "A1", Some(9));
        put(edit, "D1", Some(9));
        edit.clear_merged_values(r("A1:C2")).unwrap();
    });
    let expected = sheet(&format!(
        r#"<sheetData><row r="1"><c r="A1" s="9"><v>7</v></c><c r="B1" s="7"/><c r="C1" s="4"/><c r="D1" s="9"><v>7</v></c></row><row r="2"><c r="A2"/><c r="B2" s="5"/><c r="C2" s="8"/></row></sheetData>{MERGE}"#
    ));
    assert_eq!(got, expected);
}

#[test]
fn a_format_written_before_the_clear_is_kept_and_the_value_is_cleared() {
    let got = text(&merged(), |edit| {
        edit.set_cell_style(at("B1"), 6).unwrap();
        edit.set_cell_style(at("C2"), 0).unwrap();
        edit.clear_merged_values(r("A1:C2")).unwrap();
    });
    let expected = sheet(&format!(
        r#"<sheetData><row r="1"><c r="A1" s="2" t="s"><v>0</v></c><c r="B1" s="6"/><c r="C1" s="4"/></row><row r="2"><c r="A2"/><c r="B2" s="5"/><c r="C2"/></row></sheetData>{MERGE}"#
    ));
    assert_eq!(got.replace(r#" spans="1:3""#, ""), expected);
}

#[test]
fn a_value_written_after_the_clear_is_written_and_a_format_alone_after_it_clears_the_value() {
    let got = text(&merged(), |edit| {
        edit.clear_merged_values(r("A1:C2")).unwrap();
        put(edit, "B1", None);
        edit.set_cell_style(at("C1"), 9).unwrap();
        // A cell the part lacks.
        edit.set_cell_style(at("C2"), 8).unwrap();
        // The top-left cell is not cleared: its value stays.
        edit.set_cell_style(at("A1"), 1).unwrap();
        // A cell outside the cleared range.
        edit.set_cell_style(at("D1"), 1).unwrap();
    });
    let expected = sheet(&format!(
        r#"<sheetData><row r="1"><c r="A1" s="1" t="s"><v>0</v></c><c r="B1" s="3"><v>7</v></c><c r="C1" s="9"/><c r="D1" s="1"/></row><row r="2"><c r="A2"/><c r="B2" s="5"/><c r="C2" s="8"/></row></sheetData>{MERGE}"#
    ));
    assert_eq!(got.replace(r#" spans="1:3""#, ""), expected);
}

#[test]
fn a_format_over_a_cleared_cell_overrides_the_earlier_format() {
    let got = text(&merged(), |edit| {
        edit.clear_merged_values(r("A1:C2")).unwrap();
        edit.set_cell_style(at("B1"), 9).unwrap();
        edit.set_cell_style(at("B1"), 8).unwrap();
        put(edit, "C1", Some(6));
        edit.set_cell_style(at("C1"), 5).unwrap();
    });
    assert!(got.contains(r#"<c r="B1" s="8"/>"#), "{got}");
    assert!(got.contains(r#"<c r="C1" s="5"><v>7</v></c>"#), "{got}");
}

#[test]
fn a_value_over_a_cleared_cell_keeps_the_format_the_clear_kept() {
    let got = text(&merged(), |edit| {
        put(edit, "B1", Some(6));
        edit.clear_merged_values(r("A1:C2")).unwrap();
        put(edit, "B1", None);
    });
    assert!(got.contains(r#"<c r="B1" s="6"><v>7</v></c>"#), "{got}");
}

/// A sheet whose row 1 holds `cell` as B1, with A1:C2 merged.
fn with_formula(cell: &str) -> String {
    sheet(&format!(
        r#"<sheetData><row r="1"><c r="A1"/>{cell}<c r="C1"><v>2</v></c></row><row r="2"><c r="B2"><f t="shared" si="0"/><v>3</v></c></row></sheetData>{MERGE}"#
    ))
}

/// The cell, the range and the kind of the refusal that `finish` gives.
fn refused(xml: &str, act: impl FnOnce(&mut SheetEdit)) -> (String, String, FormulaRange) {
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

fn clear(edit: &mut SheetEdit) {
    edit.clear_merged_values(r("A1:C2")).unwrap();
}

#[test]
fn clearing_the_cell_of_a_shared_formula_that_has_the_ref_is_refused() {
    let xml = with_formula(r#"<c r="B1"><f t="shared" ref="B1:B2" si="0">A1</f><v>1</v></c>"#);
    let got = refused(&xml, clear);
    assert_eq!(got, ("B1".into(), "B1:B2".into(), FormulaRange::Shared));
}

#[test]
fn the_top_left_cell_of_the_cleared_range_may_hold_a_formula_that_owns_a_range() {
    let xml = sheet(&format!(
        r#"<sheetData><row r="1"><c r="A1"><f t="shared" ref="A1:A2" si="0">1</f><v>1</v></c><c r="B1"><v>2</v></c></row></sheetData>{MERGE}"#
    ));
    let got = text(&xml, clear);
    assert_eq!(
        got,
        xml.replace(r#"<c r="B1"><v>2</v></c>"#, r#"<c r="B1"/>"#)
    );
}

#[test]
fn clearing_a_cell_of_an_array_formulas_range_is_refused_except_its_top_left_cell() {
    let array = r#"<c r="B1"><f t="array" ref="B1:C2">A1</f><v>1</v></c>"#;
    // The array's top-left cell is not named: it holds the formula.
    for (range, cell) in [("A1:C2", "C1"), ("B1:C2", "C1")] {
        let mut xml = with_formula(array);
        xml = xml.replace(
            r#"<mergeCell ref="A1:C2"/>"#,
            &format!(r#"<mergeCell ref="{range}"/>"#),
        );
        let got = refused(&xml, |edit| edit.clear_merged_values(r(range)).unwrap());
        assert_eq!(
            got,
            (cell.into(), "B1:C2".into(), FormulaRange::Array),
            "{range}"
        );
    }
    // Only B1 of the array's range is cleared.
    let xml =
        with_formula(array).replace(r#"<mergeCell ref="A1:C2"/>"#, r#"<mergeCell ref="A1:B1"/>"#);
    let got = text(&xml, |edit| edit.clear_merged_values(r("A1:B1")).unwrap());
    assert!(got.contains(r#"<c r="B1"/>"#), "{got}");
    // A range that shares no cell with the array's range.
    let xml = with_formula(array)
        .replace("</mergeCells>", r#"<mergeCell ref="E1:F2"/></mergeCells>"#)
        .replace(r#"count="1""#, r#"count="2""#);
    let _ = text(&xml, |edit| edit.clear_merged_values(r("E1:F2")).unwrap());
}

#[test]
fn clearing_a_cell_of_a_data_tables_range_is_refused_with_its_first_cell_in_row_order() {
    let table = r#"<c r="B1"><f t="dataTable" ref="B1:C2" dt2D="1" r1="A1" r2="A2"/><v>1</v></c>"#;
    let got = refused(&with_formula(table), clear);
    assert_eq!(got, ("B1".into(), "B1:C2".into(), FormulaRange::DataTable));
}

#[test]
fn the_first_cell_in_row_order_is_named_whether_a_value_or_a_clear_comes_first() {
    let array = r#"<c r="B1"><f t="array" ref="B1:C2">A1</f><v>1</v></c>"#;
    // A value for B2, then the clear of C1 and B2: C1 is first in row order.
    let got = refused(&with_formula(array), |edit| {
        put(edit, "B2", None);
        clear(edit);
    });
    assert_eq!(got.0, "C1");
    // The clear of A2:C2 is for B2 and C2: a value for C1 is before them.
    let xml =
        with_formula(array).replace(r#"<mergeCell ref="A1:C2"/>"#, r#"<mergeCell ref="A2:C2"/>"#);
    let got = refused(&xml, |edit| {
        put(edit, "C1", None);
        edit.clear_merged_values(r("A2:C2")).unwrap();
    });
    assert_eq!(got.0, "C1");
    let got = refused(&xml, |edit| {
        edit.clear_merged_values(r("A2:C2")).unwrap();
        put(edit, "C2", None);
    });
    assert_eq!(got.0, "B2");
}

#[test]
fn a_formula_that_owns_nothing_known_does_not_refuse_a_clear() {
    let got = text(
        &with_formula(r#"<c r="B1"><f t="shared" si="0"/><v>1</v></c>"#),
        clear,
    );
    assert!(got.contains(r#"<c r="B1"/>"#), "{got}");
}
