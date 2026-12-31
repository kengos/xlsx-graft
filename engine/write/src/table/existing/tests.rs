//! What is read of a table part: the `insertRow`, whether the range of the table
//! can be changed, and the names of the columns of a table whose range can. The `ref` and the header rows are
//! in the tests of `SheetEdit::tables`.

use super::ExistingTable;
use xlsx_graft_xml::XmlLimits;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const COLUMNS: &str = r#"<tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns>"#;

/// The part of a table whose root has `attributes` and the content `body`.
fn part(attributes: &str, body: &str) -> String {
    format!(
        r#"<table xmlns="{NS}" xmlns:mc="{MC}" xmlns:o="urn:o" ref="A1:B3" {attributes}>{body}</table>"#
    )
}

/// The table of the part whose root has `attributes` and the content `body`.
fn table(attributes: &str, body: &str) -> ExistingTable {
    let read = ExistingTable::read(part(attributes, body).as_bytes(), &XmlLimits::default());
    read.unwrap().unwrap()
}

/// The names of the columns of the table with `attributes` and `body`, when its
/// range can be changed.
fn columns(attributes: &str, body: &str) -> Option<Vec<String>> {
    let xml = part(attributes, body);
    let names = ExistingTable::column_names(xml.as_bytes(), &XmlLimits::default());
    let names = names.unwrap();
    table(attributes, body).resizable.then_some(names)
}

fn names(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|&name| name.to_owned()).collect())
}

#[test]
fn the_insert_row_is_read_when_it_is_true() {
    for (attributes, expected) in [
        ("", false),
        (r#"insertRow="0""#, false),
        (r#"insertRow="false""#, false),
        (r#"insertRow="x""#, false),
        (r#"insertRow="1""#, true),
        (r#"insertRow="true""#, true),
        (r#"insertRow=" 1 ""#, true),
    ] {
        assert_eq!(
            table(attributes, COLUMNS).insert_row,
            expected,
            "{attributes}"
        );
    }
}

#[test]
fn the_names_of_the_columns_are_read_with_their_escapes_undone() {
    let body = concat!(
        r#"<autoFilter ref="A1:B3"/><sortState ref="A2:B3"/>"#,
        r#"<tableColumns count="9"><tableColumn id="4" name="a_x000a_b &amp; c">"#,
        r#"<calculatedColumnFormula>1</calculatedColumnFormula></tableColumn>"#,
        r#"<o:tableColumn name="no"/><tableColumn id="2" name=" x "/></tableColumns>"#,
        r#"<tableStyleInfo name="S"/><extLst><tableColumn name="no"/></extLst>"#,
    );
    assert_eq!(columns("", body), names(&["a\nb & c", " x "]));
    assert_eq!(columns("", ""), names(&[]));
}

#[test]
fn a_table_with_a_totals_row_rows_from_elsewhere_or_a_header_past_its_range_is_not_resizable() {
    for (attributes, known) in [
        (r#"totalsRowCount="0""#, true),
        (r#"totalsRowShown="1""#, true),
        (r#"tableType="worksheet""#, true),
        (r#"totalsRowCount="1""#, false),
        (r#"totalsRowCount="2""#, false),
        (r#"totalsRowCount="x""#, false),
        (r#"tableType="queryTable""#, false),
        (r#"tableType="xml""#, false),
        (r#"totalsRowCount="1" tableType="xml""#, false),
        // The range `A1:B3` has 3 rows.
        (r#"headerRowCount="0""#, true),
        (r#"headerRowCount="x""#, true),
        (r#"headerRowCount="3""#, true),
        (r#"headerRowCount="4""#, false),
    ] {
        let got = columns(attributes, COLUMNS);
        assert_eq!(got, names(&["a", "b"]).filter(|_| known), "{attributes}");
    }
}

#[test]
fn a_part_that_is_not_of_the_form_of_the_schema_is_not_resizable() {
    let filter = r#"<autoFilter ref="A1:B3"/>"#;
    let wrapped = |inner: &str| {
        format!(
            r#"<mc:AlternateContent><mc:Choice Requires="o">{inner}</mc:Choice></mc:AlternateContent>"#
        )
    };
    let cases = [
        // Twice, out of order, or unknown.
        format!("{filter}{filter}{COLUMNS}"),
        format!("{COLUMNS}{COLUMNS}"),
        format!("{COLUMNS}{filter}"),
        format!(r#"<sortState ref="A2:B3"/>{filter}{COLUMNS}"#),
        format!(r#"<tableStyleInfo name="S"/>{COLUMNS}"#),
        format!("<extLst/>{COLUMNS}"),
        format!("<other/>{COLUMNS}"),
        // In an `mc:AlternateContent`.
        format!("{}{COLUMNS}", wrapped(filter)),
        wrapped(COLUMNS),
        format!(
            "<tableColumns>{}</tableColumns>",
            wrapped(r#"<tableColumn name="a"/>"#)
        ),
        // A column with no name, and another element beside the columns.
        r#"<tableColumns><tableColumn id="1"/><tableColumn name="b"/></tableColumns>"#.to_owned(),
        r#"<tableColumns><tableColumn name="b"/><other/></tableColumns>"#.to_owned(),
    ];
    for body in cases {
        let read = table("", &body);
        assert!(!read.resizable, "{body}");
        // Its range is still known, so that nothing is written over it.
        assert_eq!(read.range.to_string(), "A1:B3", "{body}");
    }
}

#[test]
fn elements_of_other_namespaces_beside_the_children_are_not_of_the_table() {
    let body = format!(
        r#"<o:autoFilter/>{COLUMNS}<o:x><tableColumn/><other/><mc:AlternateContent/></o:x>"#
    );
    assert_eq!(columns("", &body), names(&["a", "b"]));
}

#[test]
fn the_names_of_no_more_columns_than_a_sheet_has_are_kept() {
    let body = |count: usize| {
        let column = r#"<tableColumn name="a"/>"#.repeat(count);
        format!("<tableColumns>{column}</tableColumns>")
    };
    assert_eq!(
        columns("", &body(16_384)).map(|names| names.len()),
        Some(16_384)
    );
    assert_eq!(columns("", &body(16_385)), None);
    let names = |xml: &str| ExistingTable::column_names(xml.as_bytes(), &XmlLimits::default());
    let more = names(&part("", &body(16_385))).unwrap();
    assert_eq!(more.len(), 16_384);
    assert!(names("<table>").is_err());
}
