//! What a table part says of its table, and which changes it takes: the
//! attributes of the root, the names of the columns, and each form of markup
//! compatibility element around or inside an element that a change rewrites; and
//! that what is kept of it does not grow with the part.

use super::{ExistingTable, scan};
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

fn read(xml: &str) -> Option<ExistingTable> {
    ExistingTable::read(&name(), xml.as_bytes(), &XmlLimits::default()).unwrap()
}

/// The table of the root attributes `attributes` and the children `body`.
fn table(attributes: &str, body: &str) -> Option<ExistingTable> {
    read(&format!(
        r#"<table xmlns="{NS}" {MC} {attributes}>{body}</table>"#
    ))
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
        reorderable: true,
    }
}

#[test]
fn what_is_kept_of_a_table_does_not_grow_with_its_part_but_for_the_name_of_the_part() {
    // The tables are held for every sheet an op names, with no limit on the
    // session: a field that can grow needs one, so a new field fails here.
    let ExistingTable {
        part,
        range,
        header_rows,
        has_totals,
        of_cells,
        insert_row,
        extendable,
        reorderable,
    } = plain();
    let _: PartName = part;
    let _: CellRange = range;
    let _: u32 = header_rows;
    let _: [bool; 5] = [has_totals, of_cells, insert_row, extendable, reorderable];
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
    assert_eq!(read(r#"<table xmlns="urn:x" ref="A1:B3"/>"#), None);
    let inner = format!(r#"<other xmlns="{NS}"><table ref="A1:B3">{COLUMNS}</table></other>"#);
    assert_eq!(read(&inner), None);
    let cut = ExistingTable::read(&name(), b"<table", &XmlLimits::default());
    assert!(cut.is_err());
}

#[test]
fn a_strict_part_and_a_root_with_a_prefix_are_read() {
    let body = COLUMNS.replace("<", "<x:").replace("<x:/", "</x:");
    let xml = format!(
        r#"<x:table xmlns:x="{STRICT}" ref="A1:B3"><x:autoFilter ref="A1:B3"/>{body}</x:table>"#
    );
    assert_eq!(read(&xml), Some(plain()));
}

/// Whether the columns of the table over `range` with the children `body` can be
/// put in another order, and the names the scan gives.
fn columns(range: &str, body: &str) -> (bool, Vec<String>) {
    let xml = format!(r#"<table xmlns="{NS}" ref="{range}">{body}</table>"#);
    let mut names = Vec::new();
    let named = |name: &str| names.push(name.to_owned());
    let table = scan(&name(), xml.as_bytes(), &XmlLimits::default(), named);
    (table.unwrap().unwrap().reorderable, names)
}

fn found(reorderable: bool, names: &[&str]) -> (bool, Vec<String>) {
    let names = names.iter().map(|&name| name.to_owned());
    (reorderable, names.collect())
}

fn list(columns: &str) -> String {
    format!("<tableColumns>{columns}</tableColumns>")
}

#[test]
fn the_names_are_unescaped_and_one_for_each_column_of_the_range() {
    let two = r#"<!--c--><tableColumn name="a_x000a_&lt;"><q/><tableColumn name="z"/></tableColumn> <other name="y"/><tableColumn name=""/>"#;
    assert_eq!(columns("C2:D3", &list(two)), found(true, &["a\n<", ""]));
    for range in ["C2:C3", "C2:E3"] {
        assert!(!columns(range, &list(two)).0, "{range}");
    }
    // A column with no name, also one more than the range has, and a list that is
    // not a child of the root.
    let unnamed = list(r#"<tableColumn name="a"/><tableColumn id="2"/>"#);
    assert_eq!(columns("A1:B2", &unnamed), found(false, &["a"]));
    assert_eq!(columns("A1:A2", &unnamed), found(false, &["a"]));
    let deeper = format!("<extLst>{COLUMNS}</extLst>");
    assert_eq!(columns("A1:B2", &deeper), found(false, &[]));
}

#[test]
fn a_name_is_at_most_255_utf_16_code_units_with_its_escapes_undone() {
    let named = |name: &str| {
        let body = list(&format!(
            r#"<tableColumn name="{name}"/><tableColumn name="b"/>"#
        ));
        columns("A1:B2", &body)
    };
    let long = format!("{}\n", "a".repeat(254));
    let written = format!("{}_x000a_", "a".repeat(254));
    assert_eq!(named(&written), found(true, &[&long, "b"]));
    assert_eq!(named(&"a".repeat(256)), found(false, &["b"]));
    // A surrogate pair is two code units.
    let pair = format!("{}\u{1f600}", "a".repeat(254));
    assert_eq!(named(&pair), found(false, &["b"]));
}

#[test]
fn a_table_has_at_most_the_columns_of_a_sheet() {
    let many = |count: usize| list(&r#"<tableColumn name="a"/>"#.repeat(count));
    for (count, expected) in [(16_383, false), (16_384, true), (16_385, false)] {
        assert_eq!(columns("A1:XFD2", &many(count)).0, expected, "{count}");
    }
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
    (table.extendable, table.reorderable)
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
