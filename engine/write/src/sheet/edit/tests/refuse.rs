//! A part with an element of an edited kind out of the schema's order, or
//! wrapped in `mc:AlternateContent`, is refused by `finish` (no zip, an
//! `xml_schema_invalid` at the part); a kind no call edits passes through.

use super::wrapped::MC;
use super::{SHEET, r, refusal, run, sheet, text};
use crate::sheet::{SheetEdit, SheetProtection};

/// What `refusal` says for a refusal at the first `at` of `xml` naming `name`.
fn expected(xml: &str, at: &str, name: &str) -> String {
    let offset = xml.find(at).unwrap();
    format!(
        "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {SHEET}"
    )
}

/// The body of a sheet, the start of the element, its name and the call.
type Late = (&'static str, &'static str, &'static str, fn(&mut SheetEdit));

/// The kind's name, the element and the call.
type Wrapped = (&'static str, &'static str, fn(&mut SheetEdit));

/// As [`Late`], with the body as text.
type Repeated = (String, &'static str, &'static str, fn(&mut SheetEdit));

fn merge(edit: &mut SheetEdit) {
    edit.merge(r("A1:B2")).unwrap();
}

fn protect(edit: &mut SheetEdit) {
    edit.protect(SheetProtection::default());
}

fn filter(edit: &mut SheetEdit) {
    edit.set_auto_filter(Some(r("A1:B2"))).unwrap();
}

fn no_filter(edit: &mut SheetEdit) {
    edit.set_auto_filter(None).unwrap();
}

fn width(edit: &mut SheetEdit) {
    edit.set_column_width(1, 1, Some(2.0)).unwrap();
}

fn height(edit: &mut SheetEdit) {
    edit.set_row_height(1, Some(2.0)).unwrap();
}

fn freeze(edit: &mut SheetEdit) {
    edit.freeze_panes(1, 0).unwrap();
}

#[test]
fn an_edited_element_after_its_place_is_refused() {
    let cases: [Late; 7] = [
        (
            r#"<sheetData/><pageMargins/><mergeCells count="1"><mergeCell ref="D1:E2"/></mergeCells>"#,
            "<mergeCells",
            "mergeCells",
            merge,
        ),
        (
            r#"<sheetData/><pageMargins/><sheetProtection sheet="1"/>"#,
            "<sheetProtection",
            "sheetProtection",
            protect,
        ),
        (
            r#"<sheetData/><sortState ref="A2:B2"/><autoFilter ref="A1:B2"/>"#,
            "<autoFilter",
            "autoFilter",
            filter,
        ),
        (
            r#"<sheetData/><pageMargins/><sortState ref="A2:B2"/>"#,
            "<sortState",
            "sortState",
            filter,
        ),
        (
            r#"<sheetData/><cols><col min="1" max="1" width="2"/></cols>"#,
            "<cols",
            "cols",
            width,
        ),
        (
            r#"<pageMargins/><sheetData/>"#,
            "<sheetData",
            "sheetData",
            height,
        ),
        (
            r#"<sheetData/><sheetViews><sheetView workbookViewId="0"/></sheetViews>"#,
            "<sheetViews",
            "sheetViews",
            freeze,
        ),
    ];
    for (body, at, name, call) in cases {
        let xml = sheet(body);
        assert_eq!(refusal(&xml, call), expected(&xml, at, name), "{name}");
    }
}

#[test]
fn an_edited_element_wrapped_in_alternate_content_is_refused() {
    let cases: [Wrapped; 5] = [
        (
            "mergeCells",
            r#"<mergeCells count="1"><mergeCell ref="D1:E2"/></mergeCells>"#,
            merge,
        ),
        (
            "sheetProtection",
            r#"<sheetProtection sheet="1"/>"#,
            protect,
        ),
        ("autoFilter", r#"<autoFilter ref="A1:B2"/>"#, filter),
        ("sortState", r#"<sortState ref="A2:B2"/>"#, filter),
        (
            "cols",
            r#"<cols><col min="1" max="1" width="2"/></cols>"#,
            width,
        ),
    ];
    for (name, wrapped, call) in cases {
        let wrapper = format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x">{wrapped}</mc:Choice></mc:AlternateContent>"#
        );
        let xml = sheet(&format!("<sheetData/>{wrapper}"));
        assert_eq!(
            refusal(&xml, call),
            expected(&xml, "<mc:AlternateContent", name),
            "{name}"
        );
    }
}

#[test]
fn an_autofilter_anywhere_in_a_wrapper_of_the_root_is_refused_for_a_range_and_for_none() {
    let element = r#"<autoFilter ref="A1:B2"/>"#;
    let other = r#"<mc:Choice Requires="x"><controls/></mc:Choice>"#;
    let contents = [
        format!(r#"<mc:Choice Requires="x">{element}</mc:Choice>"#),
        // Not the first element of the first `mc:Choice`.
        format!(r#"<mc:Choice Requires="x"><controls/>{element}</mc:Choice>"#),
        format!(r#"{other}<mc:Choice Requires="y">{element}</mc:Choice>"#),
        format!(r#"{other}<mc:Fallback>{element}</mc:Fallback>"#),
        // A wrapper inside the wrapper.
        format!(
            r#"{other}<mc:Fallback><mc:AlternateContent>{other}<mc:Fallback><autoFilter ref="A1:B2"></autoFilter></mc:Fallback></mc:AlternateContent></mc:Fallback>"#
        ),
    ];
    for content in contents {
        // The wrapper refused is the second one, not the empty one before it.
        let xml = sheet(&format!(
            "<sheetData/><mc:AlternateContent {MC}/><mc:AlternateContent {MC}>{content}</mc:AlternateContent>"
        ));
        let at = format!("<mc:AlternateContent {MC}>");
        for call in [filter, no_filter] {
            let expected = expected(&xml, &at, "autoFilter");
            assert_eq!(refusal(&xml, call), expected, "{content}");
        }
        // A call that does not change the filter does not refuse the part.
        assert!(text(&xml, width).contains(&content), "{content}");
    }
}

#[test]
fn a_sortstate_anywhere_in_a_wrapper_of_the_root_is_refused_when_the_filter_changes() {
    let filtered = r#"<autoFilter ref="A1:B2"/>"#;
    let sort = r#"<sortState ref="A2:B2"/>"#;
    let other = r#"<mc:Choice Requires="x"><controls/></mc:Choice>"#;
    let contents = [
        format!(r#"<mc:Choice Requires="x">{sort}</mc:Choice>"#),
        // Not the first element of the first `mc:Choice`.
        format!(r#"<mc:Choice Requires="x"><controls/>{sort}</mc:Choice>"#),
        format!(r#"{other}<mc:Choice Requires="y">{sort}</mc:Choice>"#),
        format!(r#"{other}<mc:Fallback>{sort}</mc:Fallback>"#),
        // A wrapper inside the wrapper.
        format!(
            r#"{other}<mc:Fallback><mc:AlternateContent>{other}<mc:Fallback><sortState ref="A2:B2"></sortState></mc:Fallback></mc:AlternateContent></mc:Fallback>"#
        ),
    ];
    for content in contents {
        let wrapper = format!("<mc:AlternateContent {MC}>{content}</mc:AlternateContent>");
        let with_filter = sheet(&format!("<sheetData/>{filtered}{wrapper}"));
        let with_none = sheet(&format!("<sheetData/>{wrapper}"));
        for (xml, call) in [
            (&with_filter, filter as fn(&mut SheetEdit)),
            (&with_filter, no_filter),
            (&with_none, filter),
        ] {
            let expected = expected(xml, "<mc:AlternateContent", "sortState");
            assert_eq!(refusal(xml, call), expected, "{xml}");
        }
        // The sort of a sheet with no filter does not make `None` a change.
        assert!(run(&with_none, no_filter).holds(&with_none), "{content}");
    }
}

#[test]
fn the_first_autofilter_or_sortstate_in_a_wrapper_is_the_one_a_refusal_names() {
    let wrap = |content: &str| {
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x"><controls/>{content}</mc:Choice></mc:AlternateContent>"#
        )
    };
    let (element, sort) = (
        r#"<autoFilter ref="A1:B2"/>"#,
        r#"<sortState ref="A2:B2"/>"#,
    );
    let cases = [
        (wrap(&format!("{element}{sort}")), "autoFilter"),
        (wrap(&format!("{sort}{element}")), "sortState"),
        // In two wrappers: the first is refused.
        (format!("{}{}", wrap(element), wrap(sort)), "autoFilter"),
        (format!("{}{}", wrap(sort), wrap(element)), "sortState"),
    ];
    for (body, name) in cases {
        let xml = sheet(&format!("<sheetData/>{body}"));
        let expected = expected(&xml, "<mc:AlternateContent", name);
        for call in [filter, no_filter] {
            assert_eq!(refusal(&xml, call), expected, "{body}");
        }
    }
}

#[test]
fn a_sortstate_inside_another_element_of_a_wrapper_is_not_the_sheets() {
    let sort = r#"<sortState ref="A2:B2"/>"#;
    let wrap = |content: &str| {
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x"><controls/>{content}</mc:Choice></mc:AlternateContent>"#
        )
    };
    let view = format!(
        r#"<customSheetViews><customSheetView><autoFilter ref="A1:B2">{sort}</autoFilter></customSheetView></customSheetViews>"#
    );
    for body in [
        wrap(&view),
        wrap(&format!("<extLst><ext>{sort}</ext></extLst>")),
    ] {
        let xml = sheet(&format!("<sheetData/>{body}"));
        assert!(run(&xml, no_filter).holds(&xml), "{body}");
        let expected = sheet(&format!(r#"<sheetData/><autoFilter ref="A1:B2"/>{body}"#));
        assert_eq!(text(&xml, filter), expected, "{body}");
    }
}

#[test]
fn an_autofilter_that_is_not_in_place_of_a_child_of_the_root_is_not_the_sheets() {
    let element = r#"<autoFilter ref="A1:B2"/>"#;
    let bodies = [
        // Of a custom view inside a wrapper, and in a wrapper inside the views.
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x"><customSheetViews><customSheetView>{element}</customSheetView></customSheetViews></mc:Choice></mc:AlternateContent>"#
        ),
        format!(
            r#"<customSheetViews><mc:AlternateContent {MC}><mc:Choice Requires="x">{element}</mc:Choice></mc:AlternateContent></customSheetViews>"#
        ),
        // In an `mc:Choice` that no `mc:AlternateContent` holds, and in an
        // element of the namespace that is not a branch.
        format!(r#"<mc:Choice {MC} Requires="x">{element}</mc:Choice>"#),
        format!(
            r#"<mc:AlternateContent {MC}><mc:Other>{element}</mc:Other></mc:AlternateContent>"#
        ),
        // In another element, after a wrapper is closed.
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x"><controls/></mc:Choice></mc:AlternateContent><extLst><ext>{element}</ext></extLst>"#
        ),
    ];
    for body in bodies {
        let xml = sheet(&format!("<sheetData/>{body}"));
        assert!(run(&xml, no_filter).holds(&xml), "{body}");
        let got = text(&xml, filter);
        // The range is written once, where the schema puts it, and the body
        // stays.
        let (before, after) = got.split_once(&body).unwrap();
        let written = format!("{before}{after}");
        assert_eq!(written, sheet(&format!("<sheetData/>{element}")), "{body}");
    }
}

#[test]
fn a_kind_no_call_edits_passes_through_out_of_order_or_wrapped() {
    let late =
        r#"<sheetData/><pageMargins/><mergeCells count="1"><mergeCell ref="D1:E2"/></mergeCells>"#;
    let wrapper = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x"><mergeCells count="1"><mergeCell ref="D1:E2"/></mergeCells></mc:Choice></mc:AlternateContent>"#
    );
    for body in [late.to_owned(), format!("<sheetData/>{wrapper}")] {
        let got = text(&sheet(&body), width);
        let expected = sheet(&format!(
            r#"<cols><col min="1" max="1" width="2" customWidth="1"/></cols>{body}"#
        ));
        assert_eq!(got, expected);
    }
}

#[test]
fn finish_writes_no_zip_and_reports_the_diagnostic_at_the_sheet_part() {
    let xml = sheet(
        r#"<sheetData/><pageMargins/><mergeCells count="1"><mergeCell ref="D1:E2"/></mergeCells>"#,
    );
    let got = refusal(&xml, merge);
    assert!(got.starts_with("xml_schema_invalid "), "{got}");
    assert!(got.ends_with(&format!(" {SHEET}")), "{got}");
}

#[test]
fn a_second_element_of_an_edited_kind_that_does_not_repeat_is_refused() {
    let views = r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews>"#;
    let merges = r#"<mergeCells count="1"><mergeCell ref="D1:E2"/></mergeCells>"#;
    let cases: [Repeated; 6] = [
        (
            format!("{views}{views}<sheetData/>"),
            "<sheetViews",
            "sheetViews",
            freeze,
        ),
        (
            "<sheetData/><sheetData/>".to_owned(),
            "<sheetData",
            "sheetData",
            height,
        ),
        (
            format!("<sheetData/>{merges}{merges}"),
            "<mergeCells",
            "mergeCells",
            merge,
        ),
        (
            r#"<sheetData/><sheetProtection sheet="1"/><sheetProtection sheet="1"/>"#.to_owned(),
            "<sheetProtection",
            "sheetProtection",
            protect,
        ),
        (
            r#"<sheetData/><autoFilter ref="A1:B2"/><autoFilter ref="A1:B2"/>"#.to_owned(),
            "<autoFilter",
            "autoFilter",
            filter,
        ),
        (
            r#"<sheetData/><sortState ref="A2:B2"/><sortState ref="A2:B2"/>"#.to_owned(),
            "<sortState",
            "sortState",
            filter,
        ),
    ];
    for (body, at, name, call) in cases {
        let xml = sheet(&body);
        // The second element of the kind, not the first.
        let offset = xml.rfind(at).unwrap();
        let expected = format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {SHEET}"
        );
        assert_eq!(refusal(&xml, call), expected, "{name}");
    }
}

#[test]
fn a_second_element_of_a_kind_no_call_edits_or_one_that_repeats_passes_through() {
    let merges = r#"<mergeCells count="1"><mergeCell ref="D1:E2"/></mergeCells>"#;
    let xml = sheet(&format!("<sheetData/>{merges}{merges}"));
    let got = text(&xml, width);
    let expected = sheet(&format!(
        r#"<cols><col min="1" max="1" width="2" customWidth="1"/></cols><sheetData/>{merges}{merges}"#
    ));
    assert_eq!(got, expected);
    let cols = r#"<cols><col min="1" max="1" width="9"/></cols>"#;
    let got = text(&sheet(&format!("{cols}{cols}<sheetData/>")), width);
    assert!(
        got.contains(r#"<col min="1" max="1" width="2" customWidth="1"/>"#),
        "{got}"
    );
}
