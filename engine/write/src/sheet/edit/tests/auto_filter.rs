//! `set_auto_filter`: the `autoFilter` written or left out, with its
//! conditions and the `sortState` after it.

use super::{NS, R, TABLE, open, r, run, run_in, sheet, text, zip};
use crate::sheet::{SheetEdit, SheetError};

const OLD: &str = concat!(
    r#"<autoFilter ref="A1:B9"><filterColumn colId="0"><filters><filter val="x"/></filters></filterColumn>"#,
    r#"<sortState ref="A2:B9"><sortCondition ref="A2:A9"/></sortState></autoFilter>"#,
);
const SORT: &str = r#"<sortState ref="A2:B9"><sortCondition ref="B2:B9"/></sortState>"#;

#[test]
fn a_part_with_no_autofilter_gets_one_where_the_schema_puts_it() {
    let xml = sheet(
        r#"<sheetData/><sheetProtection sheet="1"/><mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#,
    );
    let got = text(&xml, |edit| {
        edit.set_auto_filter(Some(r("D10:A1"))).unwrap();
    });
    let expected = sheet(
        r#"<sheetData/><sheetProtection sheet="1"/><autoFilter ref="A1:D10"/><mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn the_autofilter_and_the_sortstate_of_the_part_are_left_out_for_the_one_given_or_for_none() {
    for (old, had) in [
        (format!("{OLD}{SORT}"), true),
        (OLD.to_owned(), true),
        (r#"<autoFilter ref="A1:B9"/>"#.to_owned(), true),
        ("<autoFilter/>".to_owned(), true),
        (SORT.to_owned(), false),
    ] {
        let xml = sheet(&format!("<sheetData/>{old}<pageMargins/>"));
        let got = text(&xml, |edit| {
            edit.set_auto_filter(Some(r("C3:D4"))).unwrap();
        });
        let expected = sheet(r#"<sheetData/><autoFilter ref="C3:D4"/><pageMargins/>"#);
        assert_eq!(got, expected, "{old}");
        // A sort with no filter is not the sort of a filter: it stays.
        let got = text(&xml, |edit| edit.set_auto_filter(None).unwrap());
        let expected = if had {
            sheet("<sheetData/><pageMargins/>")
        } else {
            xml
        };
        assert_eq!(got, expected, "{old}");
    }
}

#[test]
fn the_last_call_overrides_the_earlier_ones_and_none_on_a_sheet_with_no_filter_changes_nothing() {
    let xml = sheet("<sheetData/>");
    let got = text(&xml, |edit| {
        edit.set_auto_filter(None).unwrap();
        edit.set_auto_filter(Some(r("A1:B2"))).unwrap();
        edit.set_auto_filter(Some(r("A1:B3"))).unwrap();
    });
    assert_eq!(got, sheet(r#"<sheetData/><autoFilter ref="A1:B3"/>"#));
    let got = run(&xml, |edit| {
        edit.set_auto_filter(Some(r("A1:B2"))).unwrap();
        edit.set_auto_filter(None).unwrap();
    });
    assert!(got.holds(&xml));
}

#[test]
fn the_autofilter_of_a_custom_view_and_of_another_namespace_stay() {
    let others = concat!(
        r#"<customSheetViews><customSheetView guid="{0}"><autoFilter ref="A1:B2"/></customSheetView></customSheetViews>"#,
        r#"<o:autoFilter xmlns:o="urn:o" ref="A1"/>"#,
    );
    let xml = sheet(&format!("<sheetData/>{others}"));
    assert!(run(&xml, |edit| edit.set_auto_filter(None).unwrap()).holds(&xml));
    let got = text(&xml, |edit| {
        edit.set_auto_filter(Some(r("C1:D2"))).unwrap();
    });
    let expected = sheet(&format!(r#"<sheetData/><autoFilter ref="C1:D2"/>{others}"#));
    assert_eq!(got, expected);
}

#[test]
fn the_element_takes_the_prefix_of_the_root() {
    let xml = format!(
        r#"<x:worksheet xmlns:x="{NS}"><x:sheetData/><x:autoFilter ref="A1:B2"/><x:sortState ref="A2:B2"/></x:worksheet>"#
    );
    let got = text(&xml, |edit| {
        edit.set_auto_filter(Some(r("A1:C3"))).unwrap();
    });
    let expected = format!(
        r#"<x:worksheet xmlns:x="{NS}"><x:sheetData/><x:autoFilter ref="A1:C3"/></x:worksheet>"#
    );
    assert_eq!(got, expected);
}

#[test]
fn a_range_that_shares_a_cell_with_a_table_is_refused_and_changes_nothing() {
    let xml = sheet("<sheetData/>");
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/table" Target="../tables/table1.xml"/></Relationships>"#
    );
    let table = format!(r#"<table xmlns="{NS}" id="1" ref="C3:D5"/>"#);
    let bytes = zip(
        &[&xml],
        &[
            ("xl/worksheets/_rels/sheet1.xml.rels", "", &rels),
            ("xl/tables/table1.xml", TABLE, &table),
        ],
    );
    let got = run_in(bytes, |edit| {
        // `A1:B9` and `C6:D9` touch the table and share no cell with it.
        edit.set_auto_filter(Some(r("A1:B9"))).unwrap();
        edit.set_auto_filter(Some(r("C6:D9"))).unwrap();
        for range in ["C3:D5", "A1:C3", "D5:F9"] {
            assert_eq!(
                edit.set_auto_filter(Some(r(range))),
                Err(SheetError::AutoFilterTable {
                    range: r(range),
                    table: r("C3:D5"),
                })
            );
        }
    });
    assert_eq!(
        got.sheet(),
        sheet(r#"<sheetData/><autoFilter ref="C6:D9"/>"#)
    );
}

#[test]
fn the_message_of_the_error_names_both_ranges() {
    let error = SheetError::AutoFilterTable {
        range: r("A1:C3"),
        table: r("C3:D5"),
    };
    assert_eq!(
        error.to_string(),
        "the range A1:C3 of the auto filter overlaps the table C3:D5"
    );
    // An edit that was opened and not changed gives no such error.
    assert!(open(&sheet("<sheetData/>")).set_auto_filter(None).is_ok());
}

/// The ranges of the auto filter of the sheet `edit`, as text.
fn ranges(edit: &SheetEdit) -> Vec<String> {
    let ranges = edit.auto_filter_ranges().iter();
    ranges.map(ToString::to_string).collect()
}

#[test]
fn the_ranges_of_the_filter_are_the_refs_of_the_part_until_a_call_sets_or_removes_it() {
    let wrapped = concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"><autoFilter ref="A1:B2"/></mc:Choice>"#,
        r#"<mc:Fallback><autoFilter ref="C1:D2"/></mc:Fallback></mc:AlternateContent>"#,
    );
    for (part, expected) in [
        ("", vec![]),
        (r#"<autoFilter ref=" B9:A1 "/>"#, vec!["A1:B9"]),
        (r#"<autoFilter ref="nothing"/>"#, vec![]),
        ("<autoFilter/>", vec![]),
        (wrapped, vec!["A1:B2", "C1:D2"]),
    ] {
        let mut edit = open(&sheet(&format!("<sheetData/>{part}")));
        assert_eq!(ranges(&edit), expected, "{part}");
        edit.set_auto_filter(Some(r("E1:F2"))).unwrap();
        assert_eq!(ranges(&edit), ["E1:F2"]);
        edit.set_auto_filter(None).unwrap();
        assert!(ranges(&edit).is_empty());
    }
}
