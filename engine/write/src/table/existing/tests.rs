//! What a table part says of its table, and which changes it takes: the
//! attributes of the root, the names of the columns, and each form of markup
//! compatibility element around or inside an element that a change rewrites.

use super::ExistingTable;
use crate::sheet::CellRange;
use xlsx_graft_package::PartName;
use xlsx_graft_xml::XmlLimits;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const STRICT: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
const MC: &str = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
const COLUMNS: &str = r#"<tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns>"#;

fn name() -> PartName {
    PartName::parse("/xl/tables/table1.xml").unwrap()
}

fn read(xml: &str, named: bool) -> Option<ExistingTable> {
    ExistingTable::read(&name(), xml.as_bytes(), named, &XmlLimits::default()).unwrap()
}

/// The table of the root attributes `attributes` and the children `body`.
fn table(attributes: &str, body: &str) -> Option<ExistingTable> {
    read(
        &format!(r#"<table xmlns="{NS}" {MC} {attributes}>{body}</table>"#),
        true,
    )
}

/// A table over `A1:B3` that takes every change.
fn plain() -> ExistingTable {
    ExistingTable {
        part: name(),
        range: CellRange::parse("A1:B3").unwrap(),
        header_rows: 1,
        has_totals: false,
        of_cells: true,
        insert_row: false,
        extendable: true,
        columns: Some(vec!["a".to_owned(), "b".to_owned()]),
    }
}

#[test]
fn the_attributes_of_the_root_say_what_the_table_is() {
    let of = |attributes: &str| table(&format!(r#"ref="A1:B3" {attributes}"#), COLUMNS);
    assert_eq!(of(""), Some(plain()));
    for (value, header_rows) in [("0", 0), ("1", 1), (" 2 ", 2), ("x", 1), ("-1", 1)] {
        let expected = ExistingTable {
            header_rows,
            ..plain()
        };
        assert_eq!(
            of(&format!(r#"headerRowCount="{value}""#)),
            Some(expected),
            "{value}"
        );
    }
    for (value, has_totals) in [
        ("0", false),
        (" 0 ", false),
        ("1", true),
        ("2", true),
        ("x", true),
    ] {
        let expected = ExistingTable {
            has_totals,
            ..plain()
        };
        assert_eq!(
            of(&format!(r#"totalsRowCount="{value}""#)),
            Some(expected),
            "{value}"
        );
    }
    for (value, of_cells) in [
        ("worksheet", true),
        ("queryTable", false),
        ("xml", false),
        ("", false),
    ] {
        let expected = ExistingTable {
            of_cells,
            ..plain()
        };
        assert_eq!(
            of(&format!(r#"tableType="{value}""#)),
            Some(expected),
            "{value}"
        );
    }
    for (value, insert_row) in [("1", true), ("true", true), ("0", false), ("false", false)] {
        let expected = ExistingTable {
            insert_row,
            ..plain()
        };
        assert_eq!(
            of(&format!(r#"insertRow="{value}""#)),
            Some(expected),
            "{value}"
        );
    }
}

#[test]
fn a_root_that_is_no_table_or_has_no_range_is_no_table() {
    assert_eq!(table("", COLUMNS), None);
    assert_eq!(table(r#"ref="A""#, COLUMNS), None);
    assert_eq!(read(r#"<table xmlns="urn:x" ref="A1:B3"/>"#, true), None);
    let inner = format!(r#"<other xmlns="{NS}"><table ref="A1:B3">{COLUMNS}</table></other>"#);
    assert_eq!(read(&inner, true), None);
    let cut = ExistingTable::read(&name(), b"<table", true, &XmlLimits::default());
    assert!(cut.is_err());
}

#[test]
fn a_strict_part_and_a_root_with_a_prefix_are_read() {
    let body = COLUMNS.replace("<", "<x:").replace("<x:/", "</x:");
    let xml = format!(
        r#"<x:table xmlns:x="{STRICT}" ref="A1:B3"><x:autoFilter ref="A1:B3"/>{body}</x:table>"#
    );
    assert_eq!(read(&xml, true), Some(plain()));
}

/// The names of the columns of the table of `width` columns with the children
/// `body`.
fn columns(range: &str, body: &str) -> Option<Vec<String>> {
    table(&format!(r#"ref="{range}""#), body).unwrap().columns
}

fn list(columns: &str) -> String {
    format!("<tableColumns>{columns}</tableColumns>")
}

#[test]
fn the_names_are_unescaped_and_one_for_each_column_of_the_range() {
    let two = r#"<!--c--><tableColumn name="a_x000a_&lt;"><q/><tableColumn name="z"/></tableColumn> <other name="y"/><tableColumn name=""/>"#;
    assert_eq!(
        columns("C2:D3", &list(two)),
        Some(vec!["a\n<".to_owned(), String::new()])
    );
    for range in ["C2:C3", "C2:E3"] {
        assert_eq!(columns(range, &list(two)), None, "{range}");
    }
    // A column with no name, and a list that is not a child of the root.
    assert_eq!(
        columns(
            "A1:B2",
            &list(r#"<tableColumn name="a"/><tableColumn id="2"/>"#)
        ),
        None
    );
    assert_eq!(
        columns("A1:B2", &format!("<extLst>{COLUMNS}</extLst>")),
        None
    );
    // Excel gives a column a name of at most 255 UTF-16 code units, counted with
    // the escapes undone; the last of these is a surrogate pair past them.
    let named = |name: &str| {
        let body = list(&format!(
            r#"<tableColumn name="{name}"/><tableColumn name="b"/>"#
        ));
        columns("A1:B2", &body)
    };
    let long = format!("{}\n", "a".repeat(254));
    let written = format!("{}_x000a_", "a".repeat(254));
    assert_eq!(named(&written), Some(vec![long, "b".to_owned()]));
    assert_eq!(named(&"a".repeat(256)), None);
    assert_eq!(named(&format!("{}\u{1f600}", "a".repeat(254))), None);
    // Two tables of a sheet do not keep their names.
    let xml = format!(r#"<table xmlns="{NS}" ref="A1:B3">{COLUMNS}</table>"#);
    let unnamed = ExistingTable {
        columns: None,
        ..plain()
    };
    assert_eq!(read(&xml, false), Some(unnamed));
}

#[test]
fn a_table_has_at_most_the_columns_of_a_sheet() {
    let many = |count: usize| list(&r#"<tableColumn name="a"/>"#.repeat(count));
    let all = columns("A1:XFD2", &many(16_384)).unwrap();
    assert_eq!(all.len(), 16_384);
    assert_eq!(columns("A1:XFD2", &many(16_385)), None);
}

fn alternate(content: &str) -> String {
    format!(
        r#"<mc:AlternateContent><mc:Choice Requires="x">{content}</mc:Choice><mc:Fallback>{content}</mc:Fallback></mc:AlternateContent>"#
    )
}

/// Whether the table with the children `body` can be given another range, and
/// its columns another order.
fn takes(body: &str) -> (bool, bool) {
    let table = table(r#"ref="A1:B3""#, body).unwrap();
    (table.extendable, table.columns.is_some())
}

#[test]
fn an_element_a_change_rewrites_is_a_child_of_the_root_and_the_only_one_of_its_kind() {
    let filter = r#"<autoFilter ref="A1:B3"/>"#;
    let sort = r#"<sortState ref="A2:B3"/>"#;
    let column = r#"<tableColumn name="a"/>"#;
    for (body, expected) in [
        (format!("{filter}{sort}{COLUMNS}"), (true, true)),
        (format!("{filter}{filter}{COLUMNS}"), (false, false)),
        (format!("{COLUMNS}{COLUMNS}"), (true, false)),
        (format!("{sort}{sort}{COLUMNS}"), (true, true)),
        // Around an element.
        (format!("{}{COLUMNS}", alternate(filter)), (false, false)),
        (
            format!("{filter}{}{COLUMNS}", alternate(filter)),
            (false, false),
        ),
        (format!("{}{COLUMNS}", alternate(sort)), (true, false)),
        (format!("{filter}{}", alternate(COLUMNS)), (true, false)),
        (format!("{COLUMNS}{}", alternate(COLUMNS)), (true, false)),
        // Around another kind.
        (
            format!("{COLUMNS}{}", alternate("<tableStyleInfo/>")),
            (true, true),
        ),
        // As a child of an element.
        (
            format!(
                r#"<autoFilter ref="A1:B3">{}</autoFilter>{COLUMNS}"#,
                alternate(r#"<filterColumn colId="0"/>"#)
            ),
            (true, false),
        ),
        (
            list(&format!("{column}{}", alternate(column))),
            (true, false),
        ),
        (
            list(&format!("{column}{column}{}", alternate(""))),
            (true, false),
        ),
        // Deeper: the form of an icon filter Excel writes, and others.
        (
            format!(
                r#"<autoFilter ref="A1:B3"><filterColumn colId="0">{}</filterColumn></autoFilter>{COLUMNS}"#,
                alternate("<iconFilter/>")
            ),
            (true, true),
        ),
        (
            format!(
                r#"<sortState ref="A2:B3">{}</sortState>{COLUMNS}"#,
                alternate("<sortCondition/>")
            ),
            (true, true),
        ),
        (
            list(&format!(
                r#"{column}<tableColumn name="b">{}</tableColumn>"#,
                alternate("<calculatedColumnFormula/>")
            )),
            (true, true),
        ),
    ] {
        assert_eq!(takes(&body), expected, "{body}");
    }
}
