//! `SheetEdit::replace_rows`: the content of `sheetData` replaced by the rows
//! given (in a part that has rows, an empty `sheetData`, a part with none,
//! and under a root with a prefix), the `dimension` set to the cells of the
//! rows, the bytes after `sheetData` kept, the calls refused before and after
//! the replacement, the calls that are still accepted, a part that is
//! refused, and `last_row`.

use super::append_heights::spooled;
use super::{SHEET, VIEWS, at, open, r, refusal, sheet, sheet_with_views, text};
use crate::sheet::{SheetEdit, SheetError, SheetProtection};
use xlsx_graft_cell::{CellValue, DateSystem};

const SYSTEM: DateSystem = DateSystem::Compatibility1900;
const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// A sheet whose rows hold two cells and whose last row is 3.
const BASE: &str =
    r#"<sheetData><row r="1"><c r="A1"><v>9</v></c></row><row r="3"><c r="B3"/></row></sheetData>"#;

/// The rows written for cell B2 holding 1 and a height-only row 5.
fn two() -> crate::SpooledRows {
    spooled(&[(2, None, &[2]), (5, Some(9.0), &[])])
}

/// The XML of `two`.
const TWO: &str = concat!(
    r#"<row r="2"><c r="B2"><v>1</v></c></row>"#,
    r#"<row r="5" ht="9" customHeight="1"/>"#,
);

/// The part `xml` written with its rows replaced by `two`.
fn replaced(xml: &str) -> String {
    text(xml, |edit| edit.replace_rows(two()).unwrap())
}

#[test]
fn the_content_of_sheetdata_is_replaced_by_the_rows() {
    for body in [
        BASE,
        "<sheetData/>",
        "<sheetData></sheetData>",
        r#"<sheetData> <row r="7"/><!--c--><x:odd xmlns:x="urn:x"/></sheetData>"#,
    ] {
        let expected = sheet_with_views(&format!("<sheetData>{TWO}</sheetData>"));
        assert_eq!(replaced(&sheet_with_views(body)), expected, "{body}");
    }
}

#[test]
fn the_start_tag_of_sheetdata_with_attributes_is_kept() {
    for body in [
        r#"<sheetData foo="1"/>"#,
        r#"<sheetData foo="1"><row r="7"/></sheetData>"#,
    ] {
        let expected = sheet_with_views(&format!(r#"<sheetData foo="1">{TWO}</sheetData>"#));
        assert_eq!(replaced(&sheet_with_views(body)), expected, "{body}");
    }
    // Rows with nothing to write leave the start tag as an empty element.
    let got = text(
        &sheet(r#"<sheetData foo="1"><row r="7"/></sheetData>"#),
        |edit| {
            edit.replace_rows(spooled(&[])).unwrap();
        },
    );
    assert_eq!(got, sheet(r#"<sheetData foo="1"/>"#));
}

#[test]
fn a_part_with_no_sheetdata_gets_one_where_the_schema_puts_it() {
    let got = replaced(&sheet_with_views("<pageMargins/>"));
    assert_eq!(
        got,
        sheet_with_views(&format!("<sheetData>{TWO}</sheetData><pageMargins/>"))
    );
    let got = replaced(&sheet_with_views(""));
    assert_eq!(
        got,
        sheet_with_views(&format!("<sheetData>{TWO}</sheetData>"))
    );
}

#[test]
fn rows_with_no_row_to_write_leave_sheetdata_empty_and_add_no_sheetdata_to_a_part_that_has_none() {
    for rows in [spooled(&[]), spooled(&[(5, None, &[])])] {
        let got = text(&sheet(BASE), |edit| edit.replace_rows(rows).unwrap());
        assert_eq!(got, sheet("<sheetData/>"));
    }
    let got = text(&sheet("<sheetData/>"), |edit| {
        edit.replace_rows(spooled(&[])).unwrap();
    });
    assert_eq!(got, sheet("<sheetData/>"));
    let xml = sheet("<pageMargins/>");
    let got = text(&xml, |edit| edit.replace_rows(spooled(&[])).unwrap());
    assert_eq!(got, xml);
}

#[test]
fn a_root_with_a_prefix_gets_the_rows_with_the_prefix_on_every_element() {
    let rows = concat!(
        r#"<x:row r="2"><x:c r="B2"><x:v>1</x:v></x:c></x:row>"#,
        r#"<x:row r="5" ht="9" customHeight="1"/>"#,
    );
    let views = r#"<x:sheetViews><x:sheetView workbookViewId="0"/></x:sheetViews>"#;
    for (body, expected) in [
        (
            r#"<x:sheetData><x:row r="1"><x:c r="A1"/></x:row></x:sheetData>"#,
            format!("<x:sheetData>{rows}</x:sheetData>"),
        ),
        (
            "<x:sheetData/>",
            format!("<x:sheetData>{rows}</x:sheetData>"),
        ),
        (
            "<x:pageMargins/>",
            format!("<x:sheetData>{rows}</x:sheetData><x:pageMargins/>"),
        ),
    ] {
        let xml = format!(r#"<x:worksheet xmlns:x="{NS}">{body}</x:worksheet>"#);
        let got = text(&xml, |edit| edit.replace_rows(two()).unwrap());
        // The height of row 5 adds a `sheetViews` with the prefix.
        assert_eq!(
            got,
            format!(r#"<x:worksheet xmlns:x="{NS}">{views}{expected}</x:worksheet>"#)
        );
    }
    let xml = format!(
        r#"<x:worksheet xmlns:x="{NS}"><x:sheetData><x:row r="1"/></x:sheetData></x:worksheet>"#
    );
    let got = text(&xml, |edit| edit.replace_rows(spooled(&[])).unwrap());
    assert_eq!(
        got,
        format!(r#"<x:worksheet xmlns:x="{NS}"><x:sheetData/></x:worksheet>"#)
    );
}

#[test]
fn the_bytes_before_and_after_sheetdata_are_kept() {
    let before = r#"<sheetPr codeName="a"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/>"#;
    let after = r#"<mergeCells count="1"><mergeCell ref="C1:D2"/></mergeCells> <pageMargins left="0.7"/><drawing/><!--end-->"#;
    let xml = sheet(&format!("{before}{BASE}{after}"));
    let expected = sheet(&format!("{before}<sheetData>{TWO}</sheetData>{after}"));
    assert_eq!(replaced(&xml), expected);
}

#[test]
fn the_dimension_is_set_to_the_cells_of_the_rows_whatever_the_part_has() {
    // The dimensions the part may have: a larger range, a smaller one, a
    // `ref` that is no range, an empty one, none, and other attributes.
    let dimensions = [
        r#"<dimension ref="A1:Z99"/>"#,
        r#"<dimension ref="B2:B2"/>"#,
        r#"<dimension ref="zz"/>"#,
        r#"<dimension ref=""/>"#,
        "<dimension/>",
        r#"<dimension x="1" ref=" a1 "></dimension>"#,
    ];
    let rows = r#"<row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>1</v></c></row><row r="4" ht="3" customHeight="1"><c r="C4"><v>1</v></c></row>"#;
    for dimension in dimensions {
        let xml = sheet(&format!("{dimension}{VIEWS}{BASE}"));
        let got = text(&xml, |edit| {
            edit.replace_rows(spooled(&[(2, None, &[1, 2]), (4, Some(3.0), &[3])]))
                .unwrap();
        });
        assert!(
            got.contains(r#"ref="A2:C4""#) && got.contains(rows),
            "{dimension}: {got}"
        );
        // The attributes of the element other than `ref` stay.
        assert_eq!(got.contains(r#"x="1""#), dimension.contains("x="));
    }
}

#[test]
fn the_dimension_is_one_cell_for_one_cell_and_a1_for_no_cell() {
    let cases = [
        (spooled(&[(3, None, &[2])]), "B3"),
        (spooled(&[(3, Some(9.0), &[])]), "A1"),
        (spooled(&[]), "A1"),
    ];
    for (rows, reference) in cases {
        let xml = sheet(&format!(r#"<dimension ref="A1:E9"/>{VIEWS}{BASE}"#));
        let got = text(&xml, |edit| edit.replace_rows(rows).unwrap());
        assert!(
            got.starts_with(&format!(
                r#"<worksheet xmlns="{NS}"><dimension ref="{reference}"/>"#
            )),
            "{got}"
        );
    }
}

#[test]
fn a_part_with_no_dimension_gets_none() {
    assert!(!replaced(&sheet(BASE)).contains("dimension"));
    assert!(!replaced(&sheet("<pageMargins/>")).contains("dimension"));
}

#[test]
fn a_dimension_after_sheetdata_is_refused_as_it_is_for_a_cell_written() {
    let xml = sheet(r#"<sheetData/><dimension ref="A1"/>"#);
    let offset = xml.find("<dimension").unwrap();
    let got = refusal(&xml, |edit| edit.replace_rows(two()).unwrap());
    assert_eq!(
        got,
        format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: dimension) {SHEET}"
        )
    );
}

#[test]
fn the_row_elements_of_the_part_are_not_parsed_so_an_r_that_is_not_a_row_or_cell_reference_does_not_refuse_the_replacement()
 {
    let body = r#"<sheetData><row r="zz"><c r="Q"/></row><row r="0"/><row r="2000000"><c r="A1"/></row><row><c r="XFE9"/></row></sheetData>"#;
    let expected = sheet_with_views(&format!("<sheetData>{TWO}</sheetData>"));
    assert_eq!(replaced(&sheet_with_views(body)), expected);
}

/// Writes the number 1 in `cell`.
fn put(edit: &mut SheetEdit, cell: &str) {
    let value = CellValue::Integer(1);
    let _ = edit.set_cell(at(cell), &value, None, SYSTEM).unwrap();
}

/// A sheet that merges `A1:B2`.
fn merged() -> String {
    sheet(&format!(
        r#"{BASE}<mergeCells count="1"><mergeCell ref="A1:B2"/></mergeCells>"#
    ))
}

#[test]
fn each_call_that_changes_the_rows_is_refused_after_the_replacement() {
    let mut edit = open(&merged());
    edit.replace_rows(two()).unwrap();
    let value = CellValue::Integer(1);
    let refused = SheetError::RowsReplaced;
    assert_eq!(
        edit.set_cell(at("A9"), &value, None, SYSTEM).unwrap_err(),
        refused
    );
    assert_eq!(edit.set_cell_style(at("A9"), 1), Err(refused.clone()));
    assert_eq!(edit.set_row_height(9, Some(1.0)), Err(refused.clone()));
    assert_eq!(edit.set_row_height(9, None), Err(refused.clone()));
    assert_eq!(
        edit.append_rows(spooled(&[(9, None, &[1])])),
        Err(refused.clone())
    );
    assert_eq!(
        edit.append_rows(spooled(&[(9, None, &[])])),
        Err(refused.clone())
    );
    assert_eq!(edit.clear_merged_values(r("A1:B2")), Err(refused.clone()));
    assert_eq!(
        edit.replace_rows(spooled(&[(9, None, &[1])])),
        Err(refused.clone())
    );
    assert_eq!(refused.to_string(), "the rows of sheetData are replaced");
}

#[test]
fn the_replacement_is_refused_before_the_arguments_of_the_call_are_checked() {
    let mut edit = open(&sheet(BASE));
    edit.replace_rows(two()).unwrap();
    assert_eq!(
        edit.set_row_height(0, Some(1.0)),
        Err(SheetError::RowsReplaced)
    );
    assert_eq!(
        edit.set_row_height(1, Some(-1.0)),
        Err(SheetError::RowsReplaced)
    );
    assert_eq!(
        edit.clear_merged_values(r("A1:B2")),
        Err(SheetError::RowsReplaced)
    );
    let nan = CellValue::Number(f64::NAN);
    let error = edit.set_cell(at("A1"), &nan, None, SYSTEM).unwrap_err();
    assert_eq!(error, SheetError::RowsReplaced);
}

#[test]
fn the_replacement_is_refused_after_each_call_that_changes_the_rows() {
    let edited = "the rows of sheetData are already edited, so they cannot be replaced";
    type Call = fn(&mut SheetEdit);
    let calls: [(&str, Call); 7] = [
        ("set_cell", |edit| put(edit, "A9")),
        ("set_cell_style", |edit| {
            edit.set_cell_style(at("A9"), 1).unwrap();
        }),
        ("set_row_height", |edit| {
            edit.set_row_height(9, Some(1.0)).unwrap();
        }),
        ("set_row_height None", |edit| {
            edit.set_row_height(9, None).unwrap();
        }),
        ("append_rows", |edit| {
            edit.append_rows(spooled(&[(9, None, &[1])])).unwrap();
        }),
        // Rows with no cell are an append too.
        ("append_rows with no cell", |edit| {
            edit.append_rows(spooled(&[])).unwrap();
        }),
        ("clear_merged_values", |edit| {
            edit.clear_merged_values(r("A1:B2")).unwrap();
        }),
    ];
    for (name, call) in calls {
        let mut edit = open(&merged());
        call(&mut edit);
        let error = edit.replace_rows(two()).unwrap_err();
        assert_eq!(error, SheetError::RowsEdited, "{name}");
        assert_eq!(error.to_string(), edited, "{name}");
    }
}

#[test]
fn a_refused_call_changes_nothing() {
    let xml = merged();
    let only = text(&xml, |edit| edit.replace_rows(two()).unwrap());
    let got = text(&xml, |edit| {
        edit.replace_rows(two()).unwrap();
        put_refused(edit);
    });
    assert_eq!(got, only);
    // And the replacement refused after a cell written leaves the cell.
    let only = text(&xml, |edit| put(edit, "A9"));
    let got = text(&xml, |edit| {
        put(edit, "A9");
        assert_eq!(edit.replace_rows(two()), Err(SheetError::RowsEdited));
    });
    assert_eq!(got, only);
    assert!(!got.contains(r#"r="5""#));
}

/// Calls that are all refused after the replacement.
fn put_refused(edit: &mut SheetEdit) {
    let value = CellValue::Integer(1);
    let _ = edit.set_cell(at("A9"), &value, None, SYSTEM).unwrap_err();
    edit.set_cell_style(at("A9"), 1).unwrap_err();
    edit.set_row_height(9, Some(1.0)).unwrap_err();
    edit.append_rows(spooled(&[(9, None, &[1])])).unwrap_err();
    edit.clear_merged_values(r("A1:B2")).unwrap_err();
    edit.replace_rows(spooled(&[(9, None, &[1])])).unwrap_err();
}

#[test]
fn the_calls_outside_sheetdata_are_accepted_with_the_replacement() {
    let xml = sheet(&format!(r#"{BASE}<pageMargins left="1"/>"#));
    let got = text(&xml, |edit| {
        edit.replace_rows(two()).unwrap();
        edit.merge(r("C1:D2")).unwrap();
        edit.set_column_width(1, 2, Some(3.0)).unwrap();
        edit.freeze_panes(1, 0).unwrap();
        edit.protect(SheetProtection::default());
    });
    for needle in [
        TWO,
        r#"<mergeCell ref="C1:D2"/>"#,
        r#"<col min="1" max="2" width="3" customWidth="1"/>"#,
        r#"<pane "#,
        "<sheetProtection",
        r#"<pageMargins left="1"/>"#,
    ] {
        assert!(got.contains(needle), "{needle}: {got}");
    }
    assert!(!got.contains(r#"<c r="B3"/>"#));
}

#[test]
fn a_sheetdata_after_its_place_wrapped_or_repeated_is_refused_as_for_a_cell_written() {
    let wrapper = format!(
        r#"<mc:AlternateContent {}><mc:Choice Requires="x"><sheetData/></mc:Choice></mc:AlternateContent>"#,
        super::wrapped::MC
    );
    // The body, the element that is refused (its start tag or its
    // wrapper's) and which of that text in the body it is.
    for (body, element, nth) in [
        ("<pageMargins/><sheetData/>", "<sheetData", 0),
        (wrapper.as_str(), "<mc:AlternateContent", 0),
        ("<sheetData/><sheetData/>", "<sheetData", 1),
    ] {
        let xml = sheet(body);
        let offset = xml.match_indices(element).nth(nth).unwrap().0;
        let got = refusal(&xml, |edit| edit.replace_rows(two()).unwrap());
        assert_eq!(
            got,
            format!(
                "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: sheetData) {SHEET}"
            ),
            "{body}"
        );
    }
}

#[test]
fn last_row_is_the_last_row_of_the_rows_written_and_not_a_row_of_the_part() {
    let mut edit = open(&sheet(BASE));
    assert_eq!(edit.last_row(), 3);
    edit.replace_rows(spooled(&[(2, None, &[1])])).unwrap();
    assert_eq!(edit.last_row(), 2);

    let mut edit = open(&sheet(BASE));
    edit.replace_rows(spooled(&[(1, None, &[1]), (8, Some(9.0), &[])]))
        .unwrap();
    assert_eq!(edit.last_row(), 8);

    let mut edit = open(&sheet(BASE));
    edit.replace_rows(spooled(&[(7, None, &[])])).unwrap();
    assert_eq!(edit.last_row(), 0);
}

#[test]
fn unmerge_and_unprotect_are_accepted_with_the_replacement() {
    let xml = sheet(&format!(
        r#"{BASE}<sheetProtection sheet="1"/><mergeCells count="1"><mergeCell ref="A1:B2"/></mergeCells>"#
    ));
    let got = text(&xml, |edit| {
        edit.replace_rows(two()).unwrap();
        edit.unmerge(r("A1:B2")).unwrap();
        edit.unprotect();
    });
    assert!(got.contains(TWO));
    assert!(!got.contains("mergeCell") && !got.contains("sheetProtection"));
}

#[test]
fn a_root_with_a_prefix_gets_its_prefixed_dimension_set_to_the_cells_of_the_rows() {
    let xml = format!(
        r#"<x:worksheet xmlns:x="{NS}"><x:dimension ref="A1:Z99"/><x:sheetData/></x:worksheet>"#
    );
    let got = text(&xml, |edit| {
        edit.replace_rows(spooled(&[(2, None, &[1, 2]), (4, None, &[3])]))
            .unwrap();
    });
    assert!(got.contains(r#"<x:dimension ref="A2:C4"/>"#), "{got}");
}

#[test]
fn a_dimension_wrapped_in_alternate_content_is_refused_also_for_rows_with_no_cell() {
    let wrapper = format!(
        r#"<mc:AlternateContent {}><mc:Choice Requires="x"><dimension ref="A1"/></mc:Choice></mc:AlternateContent>"#,
        super::wrapped::MC
    );
    let xml = sheet(&format!("{wrapper}<sheetData/>"));
    let offset = xml.find("<mc:AlternateContent").unwrap();
    let got = refusal(&xml, |edit| edit.replace_rows(spooled(&[])).unwrap());
    assert_eq!(
        got,
        format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: dimension) {SHEET}"
        )
    );
}

#[test]
fn the_replacement_is_accepted_after_the_calls_outside_sheetdata() {
    let xml = sheet(&format!(r#"{BASE}<pageMargins left="1"/>"#));
    let got = text(&xml, |edit| {
        edit.merge(r("C1:D2")).unwrap();
        edit.set_column_width(1, 2, Some(3.0)).unwrap();
        edit.freeze_panes(1, 0).unwrap();
        edit.protect(SheetProtection::default());
        edit.replace_rows(two()).unwrap();
    });
    for needle in [
        TWO,
        r#"<mergeCell ref="C1:D2"/>"#,
        r#"<col min="1" max="2" width="3" customWidth="1"/>"#,
        "<pane ",
        "<sheetProtection",
    ] {
        assert!(got.contains(needle), "{needle}: {got}");
    }
    let xml = merged();
    let got = text(&xml, |edit| {
        edit.unmerge(r("A1:B2")).unwrap();
        edit.unprotect();
        edit.replace_rows(two()).unwrap();
    });
    assert!(got.contains(TWO) && !got.contains("mergeCell"));
}
