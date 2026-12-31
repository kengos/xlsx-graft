//! The filter calls on a part that holds an `autoFilter` or a `sortState` in
//! an `mc:AlternateContent` child of the root: the first one that is a child
//! of an `mc:Choice` or `mc:Fallback` refuses the part wherever it is there,
//! and one that is in an element of another kind is not the filter of the sheet.
//! `veil.rs` has every form, for every kind.

use super::wrapped::MC;
use super::{SHEET, at, refusal, run, sheet, text};
use crate::sheet::{AutoFilter, SheetEdit};
use xlsx_graft_cell::{CellValue, DateSystem};

const FILTER: &str = r#"<autoFilter ref="A1:B2"/>"#;
const SORT: &str = r#"<sortState ref="A1:B2"/>"#;
const NEW: &str = r#"<autoFilter ref="B2:D10"/>"#;
/// A filter that belongs to a custom view, not to the sheet.
const VIEW: &str = r#"<customSheetViews><customSheetView guid="{0}"><autoFilter ref="A1:B2"/></customSheetView></customSheetViews>"#;

fn set(edit: &mut SheetEdit) {
    edit.set_auto_filter(AutoFilter::new(super::r("B2:D10")));
}

fn wrapper(content: &str) -> String {
    format!("<mc:AlternateContent {MC}>{content}</mc:AlternateContent>")
}

fn choice(content: &str) -> String {
    format!(r#"<mc:Choice Requires="x">{content}</mc:Choice>"#)
}

/// The refusal of the element `name` in the wrapper that starts at `offset`.
fn refused(offset: usize, name: &str) -> String {
    format!(
        "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {SHEET}"
    )
}

/// The contents of a wrapper that hold `element` in each place it counts.
fn places(element: &str) -> Vec<String> {
    let nested = format!("<mc:AlternateContent>{}</mc:AlternateContent>", {
        choice(element)
    });
    let comments = "<!--c-->".repeat(300);
    vec![
        choice(&format!("<sheetCalcPr/>{element}")),
        choice(&format!("<sheetCalcPr><a><b/></a></sheetCalcPr>{element}")),
        format!(r#"<mc:Choice Requires="x"/><mc:Fallback>{element}</mc:Fallback>"#),
        format!("{}{}", choice("<sheetCalcPr/>"), choice(element)),
        format!("{}{}", choice(""), choice(element)),
        choice(&format!("{comments}{element}")),
        choice(&format!("<!--c-->{nested}")),
        format!(
            "{}<mc:Fallback>{nested}</mc:Fallback>",
            choice("<sheetCalcPr/>")
        ),
        choice(&format!(
            "<mc:AlternateContent>{}</mc:AlternateContent>{element}",
            choice("<sheetCalcPr/>")
        )),
        // Not well made: no `mc:Choice`, and one in another.
        element.to_owned(),
        choice(&choice(element)),
    ]
}

#[test]
fn a_filter_anywhere_in_a_wrapper_refuses_the_part() {
    for content in places(FILTER) {
        let xml = sheet(&format!("<sheetData/>{}", wrapper(&content)));
        let offset = xml.find("<mc:AlternateContent").unwrap();
        for call in [set, SheetEdit::remove_auto_filter] {
            assert_eq!(
                refusal(&xml, call),
                refused(offset, "autoFilter"),
                "{content}"
            );
        }
    }
}

#[test]
fn a_sort_anywhere_in_a_wrapper_refuses_the_part_with_the_filter() {
    for content in places(SORT) {
        let xml = sheet(&format!("<sheetData/>{FILTER}{}", wrapper(&content)));
        let offset = xml.find("<mc:AlternateContent").unwrap();
        for call in [set, SheetEdit::remove_auto_filter] {
            assert_eq!(
                refusal(&xml, call),
                refused(offset, "sortState"),
                "{content}"
            );
        }
    }
}

#[test]
fn the_first_element_that_counts_is_the_one_named() {
    let other = wrapper(&choice("<sheetCalcPr/>"));
    let both = wrapper(&choice(&format!("<sheetCalcPr/>{SORT}{FILTER}")));
    let filter = wrapper(&choice(FILTER));
    // An element with an end tag and a wrapper with none come before.
    let xml = sheet(&format!(
        "<sheetData></sheetData><mc:AlternateContent {MC}/>{other}{both}{filter}"
    ));
    let offset = xml.find(&both).unwrap();
    for call in [set, SheetEdit::remove_auto_filter] {
        assert_eq!(refusal(&xml, call), refused(offset, "sortState"));
    }
}

#[test]
fn the_part_is_refused_for_the_wrapper_before_anything_is_written() {
    // The value for the cell of the array formula, which comes first in the
    // part, would be refused too.
    let xml = sheet(&format!(
        r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:B1">C1:D1</f></c><c r="B1"/></row></sheetData>{}"#,
        wrapper(&choice(FILTER))
    ));
    let got = refusal(&xml, |edit| {
        set(edit);
        let value = CellValue::Integer(1);
        let _ = (edit.set_cell(at("B1"), &value, None, DateSystem::Compatibility1900)).unwrap();
    });
    let offset = xml.find("<mc:AlternateContent").unwrap();
    assert_eq!(got, refused(offset, "autoFilter"));
}

#[test]
fn a_filter_deeper_in_a_wrapper_is_not_the_one_of_the_sheet() {
    for content in [
        choice(VIEW),
        // Wrappers that are in an element of another kind.
        choice(&format!("<a>{}</a>", wrapper(&choice(FILTER)))),
        format!("<a>{FILTER}</a>"),
        format!("<a>{}</a>", choice(FILTER)),
        r#"<mc:Choice Requires="x"><q:autoFilter xmlns:q="urn:q"/></mc:Choice>"#.to_owned(),
    ] {
        // The sort at the root is then the sort of a range, which stays.
        let xml = sheet(&format!("<sheetData/>{SORT}{}", wrapper(&content)));
        let output = run(&xml, SheetEdit::remove_auto_filter);
        assert!(output.holds(&xml), "{content}");
        assert_eq!(
            text(&xml, set),
            sheet(&format!("<sheetData/>{NEW}{}", wrapper(&content))),
            "{content}"
        );
    }
    let xml = sheet(&format!(
        "<sheetData/><extLst>{}</extLst>",
        wrapper(&choice(FILTER))
    ));
    assert!(run(&xml, SheetEdit::remove_auto_filter).holds(&xml));
}

#[test]
fn a_sort_in_a_wrapper_stays_when_there_is_no_filter_to_remove() {
    for content in places(SORT) {
        let xml = sheet(&format!("<sheetData/>{}", wrapper(&content)));
        assert!(
            run(&xml, SheetEdit::remove_auto_filter).holds(&xml),
            "{content}"
        );
    }
}

#[test]
fn a_call_that_is_not_for_the_filter_takes_the_part() {
    let wrapped = wrapper(&choice(&format!("<sheetCalcPr/>{FILTER}")));
    let xml = |merges: &str| sheet(&format!("<sheetData/>{wrapped}{merges}"));
    let got = text(&xml(""), |edit| edit.merge(super::r("F1:G1")).unwrap());
    let merged = r#"<mergeCells count="1"><mergeCell ref="F1:G1"/></mergeCells>"#;
    assert_eq!(got, xml(merged));
}
