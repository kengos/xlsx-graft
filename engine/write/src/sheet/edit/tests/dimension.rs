//! The `dimension` of a part with cells written: widened to hold them when
//! they are outside the `ref` it has, as it was otherwise, and refused where
//! the part has it out of order or twice.

use super::{at, refusal, sheet, text};
use crate::sheet::SheetEdit;
use xlsx_graft_cell::{CellValue, DateSystem};

const SYSTEM: DateSystem = DateSystem::Compatibility1900;

/// Writes the number 1 in `cell`.
fn put(edit: &mut SheetEdit, cell: &str) {
    let value = CellValue::Integer(1);
    let _ = edit.set_cell(at(cell), &value, None, SYSTEM).unwrap();
}

/// The `dimension` of the sheet with `ref` that `act` leaves.
fn after(dimension: &str, act: impl FnOnce(&mut SheetEdit)) -> String {
    let got = text(&sheet(&format!("{dimension}<sheetData/>")), act);
    let end = got.find("<sheetData").unwrap();
    got[..end].replace(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
        "",
    )
}

#[test]
fn a_cell_outside_the_ref_widens_it_to_hold_the_cell() {
    let cases = [
        (
            r#"<dimension ref="B2:C3"/>"#,
            "D5",
            r#"<dimension ref="B2:D5"/>"#,
        ),
        (
            r#"<dimension ref="B2:C3"/>"#,
            "A1",
            r#"<dimension ref="A1:C3"/>"#,
        ),
        (
            r#"<dimension ref="B2:C3"/>"#,
            "A9",
            r#"<dimension ref="A2:C9"/>"#,
        ),
        (
            r#"<dimension ref="B2:C3"/>"#,
            "F1",
            r#"<dimension ref="B1:F3"/>"#,
        ),
        (
            r#"<dimension ref="B2"/>"#,
            "D4",
            r#"<dimension ref="B2:D4"/>"#,
        ),
        (
            r#"<dimension ref=" C3:B2 "/>"#,
            "A1",
            r#"<dimension ref="A1:C3"/>"#,
        ),
        // A start tag with an end tag, and the other attributes.
        (
            r#"<dimension x="1" ref="B2"></dimension>"#,
            "C3",
            r#"<dimension x="1" ref="B2:C3"></dimension>"#,
        ),
    ];
    for (dimension, cell, expected) in cases {
        assert_eq!(
            after(dimension, |edit| put(edit, cell)),
            expected,
            "{dimension} {cell}"
        );
    }
}

#[test]
fn a_lower_case_or_one_cell_ref_is_widened_only_when_a_cell_is_outside() {
    let cases = [
        ("a1:c3", "D5", r#"<dimension ref="A1:D5"/>"#),
        ("A1:A1", "B1", r#"<dimension ref="A1:B1"/>"#),
        ("A1:A1", "A1", r#"<dimension ref="A1:A1"/>"#),
        ("a1:c3", "B2", r#"<dimension ref="a1:c3"/>"#),
    ];
    for (current, cell, expected) in cases {
        let dimension = format!(r#"<dimension ref="{current}"/>"#);
        assert_eq!(
            after(&dimension, |edit| put(edit, cell)),
            expected,
            "{current} {cell}"
        );
    }
}

#[test]
fn the_ref_is_widened_to_the_smallest_range_of_the_cells_written_with_a_format_alone_included() {
    let got = after(r#"<dimension ref="B2:C3"/>"#, |edit| {
        put(edit, "D2");
        edit.set_cell_style(at("A5"), 1).unwrap();
        put(edit, "C4");
    });
    assert_eq!(got, r#"<dimension ref="A2:D5"/>"#);
}

#[test]
fn a_cell_inside_the_ref_leaves_the_dimension_as_it_was() {
    for dimension in [
        r#"<dimension ref="A1:C3"/>"#,
        // Not the usual spelling.
        r#"<dimension  ref='A1:C3' />"#,
    ] {
        assert_eq!(after(dimension, |edit| put(edit, "B2")), dimension);
    }
}

#[test]
fn a_ref_that_does_not_read_as_a_range_is_left_as_it_is() {
    for dimension in [
        r#"<dimension ref="zz"/>"#,
        "<dimension/>",
        r#"<dimension ref=""/>"#,
    ] {
        assert_eq!(after(dimension, |edit| put(edit, "Z9")), dimension);
    }
}

#[test]
fn a_part_with_no_dimension_gets_none() {
    let got = text(&sheet("<sheetData/>"), |edit| put(edit, "B2"));
    assert!(!got.contains("dimension"));
}

#[test]
fn a_dimension_is_not_changed_when_no_cell_is_written() {
    let xml = sheet(r#"<dimension ref="A1"/><sheetData/>"#);
    let got = text(&xml, |edit| edit.set_row_height(5, Some(1.0)).unwrap());
    assert!(got.contains(r#"<dimension ref="A1"/>"#));
}

#[test]
fn a_dimension_after_the_place_of_its_kind_or_a_second_one_is_refused() {
    for (xml, nth) in [
        (r#"<sheetData/><dimension ref="A1"/>"#, 1),
        (
            r#"<dimension ref="A1"/><dimension ref="A1"/><sheetData/>"#,
            2,
        ),
    ] {
        let xml = sheet(xml);
        let offset = xml.match_indices("<dimension").nth(nth - 1).unwrap().0;
        let got = refusal(&xml, |edit| put(edit, "A1"));
        let expected = format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: dimension) {}",
            super::SHEET
        );
        assert_eq!(got, expected);
    }
}
