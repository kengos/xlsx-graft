//! The part of a table with a change made: the whole XML of each kind of change,
//! and a property of parts of any shape.

mod properties;

use super::{TableChange, TableEdit};
use crate::sheet::CellRange;
use crate::tests::stored;
use crate::{PackageEdit, WriteError, WriteLimits};
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_spool::MemorySpools;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const STRICT: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
const MC: &str = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;

fn part(name: &str) -> PartName {
    PartName::parse(name).unwrap()
}

/// The package whose table part is `xml`.
fn package(xml: &str) -> Package<Cursor<Vec<u8>>> {
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    let zip = stored(&[
        (b"[Content_Types].xml", types.as_bytes()),
        (b"xl/tables/table1.xml", xml.as_bytes()),
    ]);
    let opened = Package::open(
        Cursor::new(zip),
        &Limits::default(),
        &mut Diagnostics::new(),
    );
    opened.unwrap().unwrap()
}

/// The part `xml` with `change` made.
fn written(xml: &str, change: TableChange) -> String {
    let limits = WriteLimits::default();
    let mut edit = PackageEdit::new(package(xml));
    let part = part("/xl/tables/table1.xml");
    TableEdit {
        part: part.clone(),
        change,
    }
    .apply(&mut edit, &limits)
    .unwrap();
    let mut diagnostics = Diagnostics::new();
    let bytes = edit.finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics);
    let zip = Cursor::new(bytes.unwrap().unwrap());
    let mut package = Package::open(zip, &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let index = package
        .parts()
        .iter()
        .position(|found| *found.name() == part)
        .unwrap();
    let read = package.read_xml_part(index, limits.xml.max_bytes, &mut diagnostics);
    String::from_utf8(read.unwrap().unwrap()).unwrap()
}

fn extend(range: &str) -> TableChange {
    TableChange::Extend {
        range: CellRange::parse(range).unwrap(),
    }
}

fn replace(range: &str, order: &[usize]) -> TableChange {
    TableChange::Replace {
        range: CellRange::parse(range).unwrap(),
        order: order.to_vec(),
    }
}

/// A table part as Excel writes one, with a filter by icon, a sort and a
/// calculated column.
fn excel() -> String {
    format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
            r#"<table xmlns="{}" {} mc:Ignorable="xr" xmlns:xr="urn:xr" id="4" xr:uid="{{00}}" name="T" displayName="T" ref="A1:C5" insertRow="1" totalsRowShown="0" headerRowDxfId="2">"#,
            r#"<autoFilter ref="A1:C5" xr:uid="{{01}}">"#,
            r#"<filterColumn colId="0" hiddenButton="1"/>"#,
            r#"<filterColumn colId="1"><mc:AlternateContent><mc:Choice Requires="x14"><x14:iconFilter xmlns:x14="urn:x14" iconSet="3Stars"/></mc:Choice><mc:Fallback><iconFilter iconSet="3Arrows"/></mc:Fallback></mc:AlternateContent></filterColumn>"#,
            r#"<filterColumn colId="2" showButton="0"><filters><filter val="1"/></filters></filterColumn>"#,
            r#"<sortState ref="A2:C5"><sortCondition ref="A2:A5"/></sortState></autoFilter>"#,
            r#"<sortState ref="A2:C5"><sortCondition ref="B2:B5"/></sortState>"#,
            "<tableColumns count=\"3\">\n  <tableColumn id=\"7\" name=\"a\"/>\n  <!--b-->",
            r#"<tableColumn id="2" xr:uid="{{02}}" name='b'><calculatedColumnFormula>T[a]*2</calculatedColumnFormula></tableColumn>"#,
            "<tableColumn id=\"9\" name=\"c\" />\n</tableColumns>",
            r#"<tableStyleInfo name="TableStyleMedium2" showRowStripes="1"/><extLst><ext uri="u"><autoFilter ref="A1:C5"/></ext></extLst></table>"#,
        ),
        NS, MC
    )
}

#[test]
fn a_table_that_is_extended_changes_its_two_refs_and_keeps_every_other_byte() {
    let expected = excel()
        .replace(r#" ref="A1:C5" insertRow="1""#, r#" ref="A1:C9""#)
        .replace(
            r#"<autoFilter ref="A1:C5" xr"#,
            r#"<autoFilter ref="A1:C9" xr"#,
        );
    assert_eq!(written(&excel(), extend("A1:C9")), expected);
    // With no filter, and a filter with no end tag.
    let plain =
        |range: &str, body: &str| format!(r#"<table xmlns="{NS}" ref="{range}">{body}</table>"#);
    assert_eq!(
        written(&plain("A1:B2", ""), extend("A1:B4")),
        plain("A1:B4", "")
    );
    let filter = |range: &str| plain(range, &format!(r#"<autoFilter ref="{range}"/>"#));
    assert_eq!(written(&filter("A1:B2"), extend("A1:B4")), filter("A1:B4"));
    let empty = format!(r#"<table xmlns="{NS}" insertRow="1" ref="A1:B2"/>"#);
    let expected = format!(r#"<table xmlns="{NS}" ref="A1:B4"/>"#);
    assert_eq!(written(&empty, extend("A1:B4")), expected);
}

#[test]
fn an_insert_row_that_is_filled_changes_nothing_else() {
    let expected = excel().replace(r#" insertRow="1""#, "");
    assert_eq!(written(&excel(), TableChange::FillInsertRow), expected);
}

#[test]
fn a_table_whose_rows_are_replaced_keeps_its_buttons_and_moves_its_columns_whole() {
    let xml = excel();
    let (head, rest) = xml.split_once("<autoFilter").unwrap();
    let (_, tail) = rest.split_once("</tableColumns>").unwrap();
    let head = head.replace(r#" ref="A1:C5" insertRow="1""#, r#" ref="A1:C3""#);
    let expected = |filter: &str, columns: &str| format!("{head}{filter}{columns}{tail}");
    // c, a, b: the button of `a` goes to the position 1 and that of `c` to 0.
    let filter = r#"<autoFilter ref="A1:C3" xr:uid="{01}"><filterColumn colId="0" showButton="0"/><filterColumn colId="1" hiddenButton="1"/></autoFilter>"#;
    let columns = concat!(
        "<tableColumns count=\"3\">\n  <tableColumn id=\"9\" name=\"c\" />\n  <!--b-->",
        "<tableColumn id=\"7\" name=\"a\"/>",
        r#"<tableColumn id="2" xr:uid="{02}" name='b'><calculatedColumnFormula>T[a]*2</calculatedColumnFormula></tableColumn>"#,
        "\n</tableColumns>",
    );
    assert_eq!(
        written(&xml, replace("A1:C3", &[2, 0, 1])),
        expected(filter, columns)
    );
    let filter = r#"<autoFilter ref="A1:C3" xr:uid="{01}"><filterColumn colId="0" hiddenButton="1"/><filterColumn colId="2" showButton="0"/></autoFilter>"#;
    let columns = &rest[rest.find("<tableColumns").unwrap()..rest.find("</tableColumns>").unwrap()];
    let columns = format!("{columns}</tableColumns>");
    assert_eq!(
        written(&xml, replace("A1:C3", &[0, 1, 2])),
        expected(filter, &columns)
    );
}

/// A table over `A1:B3` of the root prefix `x` in the Strict namespace, with
/// the filter `filter`.
fn strict(range: &str, filter: &str, columns: &str) -> String {
    format!(r#"<x:table xmlns:x="{STRICT}" ref="{range}">{filter}{columns}</x:table>"#)
}

#[test]
fn a_filter_is_written_without_its_conditions_in_a_strict_part_with_a_prefix() {
    let columns = r#"<x:tableColumns count="9"><x:tableColumn id="1" name="a"></x:tableColumn><x:tableColumn id="2" name="b"/></x:tableColumns>"#;
    let swapped = r#"<x:tableColumns count="2"><x:tableColumn id="2" name="b"/><x:tableColumn id="1" name="a"></x:tableColumn></x:tableColumns>"#;
    let filter = |range: &str| format!(r#"<x:autoFilter ref="{range}"/>"#);
    let filled = |inside: &str| format!(r#"<x:autoFilter ref="A1:B3">{inside}</x:autoFilter>"#);
    for before in [
        filter("A1:B3"),
        filled(""),
        // No button, no position, a position past the columns, and an element
        // that is not of the table.
        filled(r#"<x:filterColumn colId="0"><x:top10/></x:filterColumn> <!--c-->"#),
        filled(
            r#"<x:filterColumn hiddenButton="1"/><x:filterColumn colId="-1" hiddenButton="1"/>"#,
        ),
        filled(
            r#"<x:filterColumn colId="2" hiddenButton="1"/><filterColumn colId="0" hiddenButton="1"/>"#,
        ),
    ] {
        let got = written(
            &strict("A1:B3", &before, columns),
            replace("A1:B2", &[1, 0]),
        );
        assert_eq!(got, strict("A1:B2", &filter("A1:B2"), swapped), "{before}");
    }
    // Of two for one column, the first.
    let two = filled(
        r#"<x:filterColumn colId="1" hiddenButton="1"><x:filters/></x:filterColumn><x:filterColumn colId="1" showButton="0"/>"#,
    );
    let got = written(&strict("A1:B3", &two, columns), replace("A1:B2", &[1, 0]));
    let kept =
        r#"<x:autoFilter ref="A1:B2"><x:filterColumn colId="0" hiddenButton="1"/></x:autoFilter>"#;
    assert_eq!(got, strict("A1:B2", kept, swapped));
}

#[test]
fn a_part_that_does_not_have_the_columns_of_the_order_is_written_well_formed() {
    // The caller gives the order of the columns `ExistingTable` names; another
    // order moves no column that is not there.
    let table = |range: &str, columns: &str| {
        format!(r#"<table xmlns="{NS}" ref="{range}">{columns}</table>"#)
    };
    let none = [
        r#"<tableColumns count="1"/>"#,
        r#"<tableColumns count="1"> </tableColumns>"#,
    ];
    for columns in none {
        let got = written(&table("A1:B3", columns), replace("A1:A2", &[0]));
        assert_eq!(got, table("A1:A2", columns));
    }
    let one = r#"<tableColumns count="1"><tableColumn id="1" name="a"/></tableColumns>"#;
    let got = written(&table("A1:A3", one), replace("A1:A2", &[4]));
    assert_eq!(got, table("A1:A2", one));
}

#[test]
fn a_part_the_package_does_not_have_is_an_error() {
    let mut edit = PackageEdit::new(package("<table/>"));
    let missing = TableEdit {
        part: part("/xl/tables/table2.xml"),
        change: TableChange::FillInsertRow,
    };
    let error = missing
        .apply(&mut edit, &WriteLimits::default())
        .unwrap_err();
    assert!(matches!(error, WriteError::PartMissing { name } if name == "/xl/tables/table2.xml"));
}
