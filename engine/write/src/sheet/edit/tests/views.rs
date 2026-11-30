//! The `sheetViews` that a height adds to a part that has none (a
//! `set_row_height` call, and a `Row::height` of the rows `append_rows` or
//! `replace_rows` took), so that Excel for Mac shows the heights as set:
//! where it is written, and the cases in which it is not.

use super::append::spooled as spooled_cells;
use super::append_heights::spooled;
use super::wrapped::MC;
use super::{NS, SHEET, VIEWS, refusal, run, sheet, text};
use crate::sheet::SheetError;

const ROW: &str = r#"<row r="1" ht="20" customHeight="1"/>"#;

#[test]
fn a_height_adds_a_sheetviews_after_the_dimension_and_before_the_sheetformatpr() {
    let xml = sheet(r#"<dimension ref="A1"/><sheetFormatPr defaultRowHeight="15"/><sheetData/>"#);
    let got = text(&xml, |edit| edit.set_row_height(1, Some(20.0)).unwrap());
    let expected = sheet(&format!(
        r#"<dimension ref="A1"/>{VIEWS}<sheetFormatPr defaultRowHeight="15"/><sheetData>{ROW}</sheetData>"#
    ));
    assert_eq!(got, expected);
    // In a part with no `dimension` and no `sheetFormatPr`, the added
    // `sheetViews` is written before the `sheetData`.
    let got = text(&sheet("<sheetData/>"), |edit| {
        edit.set_row_height(1, Some(20.0)).unwrap()
    });
    assert_eq!(got, sheet(&format!("{VIEWS}<sheetData>{ROW}</sheetData>")));
}

#[test]
fn the_added_sheetviews_takes_the_prefix_of_the_root() {
    let xml = format!(r#"<x:worksheet xmlns:x="{NS}"><x:sheetData/></x:worksheet>"#);
    let got = text(&xml, |edit| edit.set_row_height(1, Some(20.0)).unwrap());
    let expected = format!(
        r#"<x:worksheet xmlns:x="{NS}"><x:sheetViews><x:sheetView workbookViewId="0"/></x:sheetViews><x:sheetData><x:row r="1" ht="20" customHeight="1"/></x:sheetData></x:worksheet>"#
    );
    assert_eq!(got, expected);
}

#[test]
fn a_part_with_a_sheetviews_keeps_it_as_it_was() {
    let views = r#"<sheetViews><sheetView showGridLines="0" workbookViewId="0"/></sheetViews>"#;
    let got = text(&sheet(&format!("{views}<sheetData/>")), |edit| {
        edit.set_row_height(1, Some(20.0)).unwrap()
    });
    assert_eq!(got, sheet(&format!("{views}<sheetData>{ROW}</sheetData>")));
    // Also one that is out of the order of the schema, and one with no
    // `sheetView`.
    for views in [
        r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews>"#,
        "<sheetViews/>",
    ] {
        let xml = sheet(&format!("<sheetData/>{views}"));
        let got = text(&xml, |edit| edit.set_row_height(1, Some(20.0)).unwrap());
        assert_eq!(got, sheet(&format!("<sheetData>{ROW}</sheetData>{views}")));
    }
}

#[test]
fn removing_a_height_or_setting_a_column_width_adds_no_sheetviews() {
    let xml = sheet(r#"<sheetData><row r="1" ht="20" customHeight="1"/></sheetData>"#);
    let got = text(&xml, |edit| edit.set_row_height(1, None).unwrap());
    assert_eq!(got, sheet(r#"<sheetData><row r="1"/></sheetData>"#));
    let got = text(&sheet("<sheetData/>"), |edit| {
        edit.set_column_width(1, 1, Some(9.0)).unwrap()
    });
    assert!(!got.contains("sheetViews"), "{got}");
}

#[test]
fn a_height_with_frozen_panes_writes_one_sheetviews_with_the_pane() {
    let got = text(&sheet("<sheetData/>"), |edit| {
        edit.set_row_height(1, Some(20.0)).unwrap();
        edit.freeze_panes(1, 0).unwrap();
    });
    assert_eq!(got.matches("<sheetViews>").count(), 1, "{got}");
    assert!(got.contains(r#"<pane ySplit="1""#), "{got}");
}

#[test]
fn a_height_with_nothing_frozen_writes_one_sheetviews_with_no_pane() {
    let got = text(&sheet("<sheetData/>"), |edit| {
        edit.set_row_height(1, Some(20.0)).unwrap();
        edit.freeze_panes(0, 0).unwrap();
    });
    assert_eq!(got, sheet(&format!("{VIEWS}<sheetData>{ROW}</sheetData>")));
}

#[test]
fn a_sheetviews_wrapped_in_an_alternate_content_is_not_refused_and_not_added_again() {
    let wrapper = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{VIEWS}</mc:Choice></mc:AlternateContent>"#
    );
    let xml = sheet(&format!("{wrapper}<sheetData/>"));
    let got = run(&xml, |edit| edit.set_row_height(1, Some(20.0)).unwrap()).sheet();
    assert_eq!(
        got,
        sheet(&format!("{wrapper}<sheetData>{ROW}</sheetData>"))
    );
    assert_eq!(got.matches("<sheetViews>").count(), 1, "{got}");
}

#[test]
fn a_sheetviews_wrapped_after_the_sheetdata_is_not_refused_for_a_height_and_not_added_again() {
    let wrapper = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{VIEWS}</mc:Choice><mc:Fallback>{VIEWS}</mc:Fallback></mc:AlternateContent>"#
    );
    let xml = sheet(&format!("<sheetData/>{wrapper}"));
    let got = run(&xml, |edit| edit.set_row_height(1, Some(20.0)).unwrap()).sheet();
    assert_eq!(
        got,
        sheet(&format!("<sheetData>{ROW}</sheetData>{wrapper}"))
    );
}

#[test]
fn a_wrapped_sheetviews_is_still_refused_when_panes_are_frozen() {
    let wrapper = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{VIEWS}</mc:Choice></mc:AlternateContent>"#
    );
    for body in [
        format!("{wrapper}<sheetData/>"),
        format!("<sheetData/>{wrapper}"),
    ] {
        let xml = sheet(&body);
        let got = refusal(&xml, |edit| {
            edit.set_row_height(1, Some(20.0)).unwrap();
            edit.freeze_panes(1, 0).unwrap();
        });
        let offset = xml.find("<mc:AlternateContent").unwrap();
        assert_eq!(
            got,
            format!(
                "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: sheetViews) {}",
                SHEET
            )
        );
    }
}

#[test]
fn appended_rows_with_a_height_add_a_sheetviews_and_without_one_add_none() {
    let xml = sheet("<sheetData/>");
    let got = text(&xml, |edit| {
        edit.append_rows(spooled(&[(1, Some(20.0), &[])])).unwrap();
    });
    assert_eq!(got, sheet(&format!("{VIEWS}<sheetData>{ROW}</sheetData>")));
    // A height on a row with a cell, in a part with a `dimension`.
    let xml = sheet(r#"<dimension ref="A1"/><sheetData/>"#);
    let got = text(&xml, |edit| {
        edit.append_rows(spooled(&[(1, Some(20.0), &[1])])).unwrap();
    });
    assert!(
        got.contains(&format!(r#"<dimension ref="A1"/>{VIEWS}<sheetData>"#)),
        "{got}"
    );
    // No height: no `sheetViews`.
    let got = text(&xml, |edit| {
        edit.append_rows(spooled_cells(&[(1, &[1])])).unwrap();
    });
    assert!(!got.contains("sheetViews"), "{got}");
}

#[test]
fn replaced_rows_with_a_height_add_a_sheetviews_and_without_one_add_none() {
    let xml = sheet(r#"<sheetData><row r="9"><c r="A9"/></row></sheetData>"#);
    let got = text(&xml, |edit| {
        edit.replace_rows(spooled(&[(1, Some(20.0), &[])])).unwrap();
    });
    assert_eq!(got, sheet(&format!("{VIEWS}<sheetData>{ROW}</sheetData>")));
    let got = text(&xml, |edit| {
        edit.replace_rows(spooled_cells(&[(1, &[1])])).unwrap();
    });
    assert!(!got.contains("sheetViews"), "{got}");
    // A `SpooledRows` that writes no row (`spooled(&[])`) has no height, so no
    // `sheetViews` is added.
    let got = text(&xml, |edit| edit.replace_rows(spooled(&[])).unwrap());
    assert!(!got.contains("sheetViews"), "{got}");
}

#[test]
fn rows_with_a_height_leave_the_sheetviews_of_the_part_as_it_was() {
    let views = r#"<sheetViews><sheetView showGridLines="0" workbookViewId="0"/></sheetViews>"#;
    let xml = sheet(&format!("{views}<sheetData/>"));
    let got = text(&xml, |edit| {
        edit.append_rows(spooled(&[(1, Some(20.0), &[])])).unwrap();
    });
    assert_eq!(got, sheet(&format!("{views}<sheetData>{ROW}</sheetData>")));
    let got = text(&xml, |edit| {
        edit.replace_rows(spooled(&[(1, Some(20.0), &[])])).unwrap();
    });
    assert_eq!(got, sheet(&format!("{views}<sheetData>{ROW}</sheetData>")));
}

#[test]
fn rows_with_a_height_leave_a_sheetviews_out_of_order_or_with_no_sheetview_as_it_was() {
    for views in [VIEWS, "<sheetViews/>"] {
        let xml = sheet(&format!("<sheetData/>{views}"));
        let expected = sheet(&format!("<sheetData>{ROW}</sheetData>{views}"));
        let got = text(&xml, |edit| {
            edit.append_rows(spooled(&[(1, Some(20.0), &[])])).unwrap();
        });
        assert_eq!(got, expected, "append {views}");
        let got = text(&xml, |edit| {
            edit.replace_rows(spooled(&[(1, Some(20.0), &[])])).unwrap();
        });
        assert_eq!(got, expected, "replace {views}");
    }
}

#[test]
fn a_second_append_with_a_height_is_refused_and_adds_no_sheetviews() {
    let xml = sheet("<sheetData/>");
    let got = text(&xml, |edit| {
        edit.append_rows(spooled_cells(&[(1, &[1])])).unwrap();
        let second = spooled(&[(5, Some(20.0), &[])]);
        assert_eq!(edit.append_rows(second), Err(SheetError::RowsAppended));
    });
    assert!(!got.contains("sheetViews"), "{got}");
}

#[test]
fn rows_with_a_height_leave_a_wrapped_sheetviews_as_it_was_before_or_after_the_sheetdata() {
    let wrapper = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{VIEWS}</mc:Choice></mc:AlternateContent>"#
    );
    for (before, after) in [(wrapper.as_str(), ""), ("", wrapper.as_str())] {
        let xml = sheet(&format!("{before}<sheetData/>{after}"));
        let expected = sheet(&format!("{before}<sheetData>{ROW}</sheetData>{after}"));
        let got = text(&xml, |edit| {
            edit.append_rows(spooled(&[(1, Some(20.0), &[])])).unwrap();
        });
        assert_eq!(got, expected, "append {before}{after}");
        let got = text(&xml, |edit| {
            edit.replace_rows(spooled(&[(1, Some(20.0), &[])])).unwrap();
        });
        assert_eq!(got, expected, "replace {before}{after}");
    }
}

#[test]
fn replaced_rows_with_a_height_add_the_sheetviews_after_the_replaced_dimension() {
    let xml = sheet(
        r#"<dimension ref="A1:Z99"/><sheetFormatPr defaultRowHeight="15"/><sheetData><row r="9"/></sheetData>"#,
    );
    let got = text(&xml, |edit| {
        edit.replace_rows(spooled(&[(2, Some(20.0), &[3])]))
            .unwrap();
    });
    let expected = sheet(&format!(
        r#"<dimension ref="C2"/>{VIEWS}<sheetFormatPr defaultRowHeight="15"/><sheetData><row r="2" ht="20" customHeight="1"><c r="C2"><v>1</v></c></row></sheetData>"#
    ));
    assert_eq!(got, expected);
}
