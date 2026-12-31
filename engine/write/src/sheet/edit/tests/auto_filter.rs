//! `set_auto_filter` and `remove_auto_filter`: the `autoFilter` written,
//! replaced or left out, the `sortState` that goes with it, what is refused,
//! and the table ranges a caller compares the range with.

use super::wrapped::MC;
use super::{NS, SHEET, open, part, r, refusal, run, sheet, text};
use crate::WriteLimits;
use crate::sheet::{AutoFilter, SheetEdit};
use xlsx_graft_diagnostics::Diagnostics;

const OLD: &str = r#"<autoFilter ref="A1:C9"><filterColumn colId="1"><filters><filter val="x"/></filters></filterColumn><sortState ref="A2:C9"><sortCondition ref="B2:B9"/></sortState></autoFilter>"#;
const SORT: &str = r#"<sortState ref="A2:C9"><sortCondition ref="A2:A9"/></sortState>"#;
const NEW: &str = r#"<autoFilter ref="B2:D10"/>"#;

fn set(edit: &mut SheetEdit) {
    edit.set_auto_filter(AutoFilter::new(r("D10:B2")));
}

#[test]
fn a_part_with_no_filter_gets_one_where_the_schema_puts_it() {
    let got = text(
        &sheet("<sheetData/><sheetProtection/><mergeCells/><pageMargins/>"),
        set,
    );
    assert_eq!(
        got,
        sheet(&format!(
            "<sheetData/><sheetProtection/>{NEW}<mergeCells/><pageMargins/>"
        ))
    );
    // Also in a root that has a prefix, and one whose last child it is.
    let wrap = |body: &str| format!(r#"<x:worksheet xmlns:x="{NS}">{body}</x:worksheet>"#);
    assert_eq!(
        text(&wrap("<x:sheetData/>"), set),
        wrap(r#"<x:sheetData/><x:autoFilter ref="B2:D10"/>"#)
    );
}

#[test]
fn the_filter_the_part_has_is_replaced_without_its_conditions_and_its_sort() {
    let around = |filter: &str| {
        sheet(&format!(
            r#"<sheetPr filterMode="1"/><sheetData><row r="2" hidden="1"/></sheetData>{filter}<pageMargins/>"#
        ))
    };
    for old in [OLD.to_owned(), format!("{OLD}{SORT}"), SORT.to_owned()] {
        assert_eq!(text(&around(&old), set), around(NEW), "{old}");
    }
}

#[test]
fn a_filter_removed_is_left_out_with_its_sort() {
    let xml = |filter: &str| sheet(&format!("<sheetData/>{filter}<pageMargins/>"));
    for old in [
        OLD.to_owned(),
        format!("{OLD}{SORT}"),
        "<autoFilter/>".to_owned(),
    ] {
        assert_eq!(
            text(&xml(&old), SheetEdit::remove_auto_filter),
            xml(""),
            "{old}"
        );
    }
}

#[test]
fn removing_the_filter_of_a_sheet_with_none_copies_the_part() {
    let xml = sheet(&format!("<sheetData/>{SORT}"));
    let output = run(&xml, SheetEdit::remove_auto_filter);
    assert!(output.holds(&xml));
    assert_eq!(output.sheet(), xml);
}

#[test]
fn a_call_that_is_not_for_the_filter_keeps_it_with_its_sort() {
    let xml = |last: &str| sheet(&format!("<sheetData/>{OLD}{SORT}{last}"));
    let got = text(&xml(""), |edit| edit.merge(r("F1:G1")).unwrap());
    let merged = r#"<mergeCells count="1"><mergeCell ref="F1:G1"/></mergeCells>"#;
    assert_eq!(got, xml(merged));
}

#[test]
fn the_last_call_overrides_the_earlier_ones() {
    let xml = |filter: &str| sheet(&format!("<sheetData/>{filter}"));
    let got = text(&xml(OLD), |edit| {
        set(edit);
        edit.remove_auto_filter();
    });
    assert_eq!(got, xml(""));
    let got = text(&xml(""), |edit| {
        edit.remove_auto_filter();
        edit.set_auto_filter(AutoFilter::new(r("A1:A2")));
        set(edit);
    });
    assert_eq!(got, xml(NEW));
}

#[test]
fn a_filter_or_a_sort_that_is_late_repeated_or_wrapped_is_refused() {
    let wrapped = |content: &str| {
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14">{content}</mc:Choice></mc:AlternateContent>"#
        )
    };
    let cases = [
        (
            "<sheetData/><pageMargins/><autoFilter/>".to_owned(),
            "<autoFilter",
            "autoFilter",
        ),
        (
            "<sheetData/><autoFilter/><pageMargins/><sortState/>".to_owned(),
            "<sortState",
            "sortState",
        ),
        (
            r#"<sheetData/><autoFilter/><autoFilter ref="A1:A2"/>"#.to_owned(),
            r#"<autoFilter ref"#,
            "autoFilter",
        ),
        (
            r#"<sheetData/><autoFilter/><sortState/><sortState ref="A1"/>"#.to_owned(),
            r#"<sortState ref"#,
            "sortState",
        ),
        (
            format!("<sheetData/>{}", wrapped("<autoFilter/>")),
            "<mc:AlternateContent",
            "autoFilter",
        ),
        (
            format!("<sheetData/><autoFilter/>{}", wrapped("<sortState/>")),
            "<mc:AlternateContent",
            "sortState",
        ),
    ];
    for (body, at, name) in cases {
        let xml = sheet(&body);
        let offset = xml.find(at).unwrap();
        let expected = format!(
            "xml_schema_invalid the XML breaks its schema at byte {offset} (unexpected_element: {name}) {SHEET}"
        );
        for call in [set, SheetEdit::remove_auto_filter] {
            assert_eq!(refusal(&xml, call), expected, "{body}");
        }
    }
}

#[test]
fn an_element_of_the_name_elsewhere_is_no_filter_of_the_sheet() {
    let view =
        r#"<customSheetViews><customSheetView><autoFilter/></customSheetView></customSheetViews>"#;
    let xml = sheet(&format!(
        r#"<sheetData/><autoFilter xmlns="urn:other"/>{view}"#
    ));
    let output = run(&xml, SheetEdit::remove_auto_filter);
    assert!(output.holds(&xml));
    let got = text(&sheet(&format!("<sheetData/>{view}")), set);
    assert_eq!(got, sheet(&format!("<sheetData/>{NEW}{view}")));
}

#[test]
fn the_ranges_of_the_tables_are_those_of_their_parts() {
    assert!(open(&sheet("<sheetData/>")).table_ranges().is_empty());
    let table = |range: &str| {
        format!(
            r#"<table xmlns="{NS}" id="1" name="T" displayName="T"{range} headerRowCount="0"/>"#
        )
    };
    let link = |n: u8| {
        format!(
            r#"<Relationship Id="rId{n}" Type="{}/table" Target="../tables/table{n}.xml"/>"#,
            super::R
        )
    };
    let rels = format!(
        r#"<Relationships xmlns="{}">{}{}</Relationships>"#,
        super::REL,
        link(1),
        link(2)
    );
    let (first, second) = (table(r#" ref="B2:C5""#), table(""));
    let bytes = super::zip(
        &[&sheet("<sheetData/>")],
        &[
            ("xl/worksheets/_rels/sheet1.xml.rels", "", &rels),
            ("xl/tables/table1.xml", super::TABLE, &first),
            ("xl/tables/table2.xml", super::TABLE, &second),
        ],
    );
    let mut package = super::package(bytes);
    let mut diagnostics = Diagnostics::new();
    let edit = SheetEdit::open(
        &mut package,
        &part(SHEET),
        &WriteLimits::default(),
        &mut diagnostics,
    );
    // The table without its headers is in the list, the one without a `ref`
    // is not.
    assert_eq!(edit.unwrap().unwrap().table_ranges(), [r("B2:C5")]);
}

#[test]
fn the_filter_is_written_with_the_range_it_is_given() {
    let filter = AutoFilter::new(r("B2:A1"));
    let mut out = Vec::new();
    filter.write(&mut out, "x:").unwrap();
    assert_eq!(out, br#"<x:autoFilter ref="A1:B2"/>"#);
    assert_eq!(filter.range(), r("A1:B2"));
}

#[test]
fn the_range_of_the_filter_is_the_one_of_the_part_until_a_call_changes_it() {
    for (filter, expected) in [
        (OLD, Some(r("A1:C9"))),
        (r#"<autoFilter ref=" C3 "/>"#, Some(r("C3"))),
        (
            r#"<autoFilter ref="A1:B2"/><autoFilter ref="D1:E2"/>"#,
            Some(r("A1:B2")),
        ),
        (r#"<autoFilter/><autoFilter ref="D1:E2"/>"#, None),
        (r#"<autoFilter ref="x"/>"#, None),
        ("", None),
    ] {
        let mut edit = open(&sheet(&format!("<sheetData/>{filter}")));
        assert_eq!(edit.filter_range(), expected, "{filter}");
        set(&mut edit);
        assert_eq!(edit.filter_range(), Some(r("B2:D10")), "{filter}");
        edit.remove_auto_filter();
        assert_eq!(edit.filter_range(), None, "{filter}");
    }
}
