//! Tests of the table parts added: the whole XML of a part, the name and the
//! `id` each gets, and a property of the `id`s read of table parts of any
//! shape.

use super::part::TablePart;
use super::{NewTable, TableParts};
use crate::sheet::CellRange;
use crate::structure::StructureEdit;
use crate::tests::stored;
use crate::{PackageEdit, PartWriter, WriteError, WriteLimits};
use proptest::prelude::*;
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName, Target};
use xlsx_graft_spool::MemorySpools;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const MEDIA: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";

fn table(name: &str) -> NewTable {
    NewTable {
        name: name.to_owned(),
        range: CellRange::parse("B2:C4").unwrap(),
        columns: vec!["Item".to_owned(), "Amount".to_owned()],
        style: Some("TableStyleLight1".to_owned()),
        filter_buttons: true,
    }
}

fn text(strict: bool, id: u32, table: NewTable) -> String {
    let mut out = Vec::new();
    let mut part = TablePart { strict, id, table };
    part.write(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn a_part_is_its_range_its_filter_buttons_its_columns_and_its_style() {
    assert_eq!(
        text(false, 3, table("Sales")),
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
            r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="3" name="Sales" displayName="Sales" ref="B2:C4" totalsRowShown="0">"#,
            r#"<autoFilter ref="B2:C4"/>"#,
            r#"<tableColumns count="2"><tableColumn id="1" name="Item"/><tableColumn id="2" name="Amount"/></tableColumns>"#,
            r#"<tableStyleInfo name="TableStyleLight1" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/>"#,
            "</table>",
        )
    );
}

#[test]
fn a_part_with_no_buttons_and_no_style_is_strict_and_escapes_its_names() {
    let plain = NewTable {
        columns: vec!["a_x000a_<b>".to_owned(), "\"&' ".to_owned()],
        style: None,
        filter_buttons: false,
        ..table("R_x0061_te")
    };
    assert_eq!(
        text(true, 1, plain),
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
            r#"<table xmlns="http://purl.oclc.org/ooxml/spreadsheetml/main" id="1" name="R_x005F_x0061_te" displayName="R_x005F_x0061_te" ref="B2:C4" totalsRowShown="0">"#,
            r#"<tableColumns count="2"><tableColumn id="1" name="a_x005F_x000a_&lt;b&gt;"/><tableColumn id="2" name="&quot;&amp;' "/></tableColumns>"#,
            "</table>",
        )
    );
}

/// The package of the sheet `A` and the parts `tables` (the number of the
/// part and its XML), `rels` being the Relationships part of the worksheet.
pub(super) fn package(tables: &[(u32, &str)], rels: &str) -> Package<Cursor<Vec<u8>>> {
    let overrides: String = (tables.iter())
        .map(|(n, _)| {
            format!(
                r#"<Override PartName="/xl/tables/table{n}.xml" ContentType="{MEDIA}.table+xml"/>"#
            )
        })
        .collect();
    let mut entries = vec![
        (
            "[Content_Types].xml".to_owned(),
            format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{MEDIA}.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{MEDIA}.worksheet+xml"/>{overrides}</Types>"#
            ),
        ),
        (
            "_rels/.rels".to_owned(),
            format!(
                r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/workbook.xml".to_owned(),
            format!(
                r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="A" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_owned(),
            format!(
                r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{R}/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/worksheets/sheet1.xml".to_owned(),
            format!(r#"<worksheet xmlns="{NS}"/>"#),
        ),
        (
            "xl/worksheets/_rels/sheet1.xml.rels".to_owned(),
            rels.to_owned(),
        ),
    ];
    entries.extend(
        (tables.iter()).map(|(n, xml)| (format!("xl/tables/table{n}.xml"), (*xml).to_owned())),
    );
    let entries: Vec<(&[u8], &[u8])> = (entries.iter())
        .map(|(name, text)| (name.as_bytes(), text.as_bytes()))
        .collect();
    let zip = Cursor::new(stored(&entries));
    Package::open(zip, &Limits::default(), &mut Diagnostics::new())
        .unwrap()
        .unwrap()
}

fn relationships(body: &str) -> String {
    format!(r#"<Relationships xmlns="{RELS}">{body}</Relationships>"#)
}

/// The [`TableParts`] of `package`, `None` when its workbook cannot be read.
fn parts_of(package: &mut Package<Cursor<Vec<u8>>>) -> Option<TableParts> {
    let edit = StructureEdit::open(package, &WriteLimits::default(), &mut Diagnostics::new());
    edit.unwrap().map(|edit| edit.table_parts())
}

fn sheet() -> PartName {
    PartName::parse("/xl/worksheets/sheet1.xml").unwrap()
}

/// The relationship `Id`, the part and the `id` of each table of the sheet
/// after `count` tables are added to `package`.
fn added(mut package: Package<Cursor<Vec<u8>>>, count: usize) -> Vec<(String, String, String)> {
    let mut parts = parts_of(&mut package).unwrap();
    let mut edit = PackageEdit::new(package);
    let ids: Vec<String> = (0..count)
        .map(|n| {
            let table = table(&format!("T{n}_"));
            parts.add(&mut edit, &sheet(), table).unwrap()
        })
        .collect();
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let written = edit.finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics);
    let bytes = Cursor::new(written.unwrap().unwrap());
    let mut package = Package::open(bytes, &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let relationships = package
        .part("/xl/worksheets/sheet1.xml")
        .unwrap()
        .relationships();
    let targets: Vec<(String, usize)> = (relationships.iter())
        .filter(|relationship| ids.iter().any(|id| id == relationship.id()))
        .map(|relationship| {
            assert_eq!(relationship.rel_type(), format!("{R}/table"));
            let Target::Internal(index) = relationship.target() else {
                panic!("an external table");
            };
            (relationship.id().to_owned(), *index)
        })
        .collect();
    let limit = xlsx_graft_diagnostics::Limit::default_of(1 << 20);
    targets
        .into_iter()
        .map(|(rid, index)| {
            let name = package.parts()[index].name().to_string();
            let xml = package.read_xml_part(index, limit, &mut diagnostics);
            let xml = String::from_utf8(xml.unwrap().unwrap()).unwrap();
            let id = xml.split_once(" id=\"").unwrap().1;
            (rid, name, id.split_once('"').unwrap().0.to_owned())
        })
        .collect()
}

fn found(all: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    (all.iter())
        .map(|(rid, name, id)| ((*rid).to_owned(), (*name).to_owned(), (*id).to_owned()))
        .collect()
}

#[test]
fn a_part_takes_the_least_name_and_id_that_no_other_has() {
    let tables = [
        (2, r#"<table id="1" name="a"/>"#),
        (3, r#"<table id="3" name="b"/>"#),
        (7, r#"<table name="c"/>"#),
    ];
    let rels = relationships(&format!(
        r#"<Relationship Id="rId2" Type="{R}/table" Target="../tables/table2.xml"/>"#
    ));
    assert_eq!(
        added(package(&tables, &rels), 4),
        found(&[
            ("rId1", "/xl/tables/table1.xml", "2"),
            ("rId3", "/xl/tables/table4.xml", "4"),
            ("rId4", "/xl/tables/table5.xml", "5"),
            ("rId5", "/xl/tables/table6.xml", "6"),
        ])
    );
}

#[test]
fn a_sheet_whose_relationships_are_not_known_takes_no_table() {
    let mut package = package(&[], "<Relationships");
    // The workbook is read with the relationships of its own part alone.
    let mut parts = parts_of(&mut package).unwrap();
    let mut edit = PackageEdit::new(package);
    let refused = parts.add(&mut edit, &sheet(), table("T_"));
    assert!(
        matches!(&refused, Err(WriteError::RelationshipsUnknown { name }) if name == "/xl/worksheets/sheet1.xml"),
        "{refused:?}"
    );
}

/// The roots a table part is made of.
const ROOTS: &[&str] = &[
    r#"<table id="1"/>"#,
    r#"<table id="2" id="3"/>"#,
    r#"<x:table xmlns:x="urn:x" id="2"><table id="3"/></x:table>"#,
    r#"<table id="4294967295"/>"#,
    r#"<table id="4294967296"/>"#,
    r#"<table id="-1"/>"#,
    r#"<table id="one"><tableColumns count="99999999999"/></table>"#,
    r#"<other><table id="4"/><table id="4"/></other>"#,
    "<table/>",
    "",
];

proptest! {
    /// A table part of any shape, whole or cut at a share (of 1,000) of its
    /// length: the workbook is refused, or the table added has an `id` that is
    /// a positive number no part holds as one.
    #[test]
    fn a_table_added_beside_parts_of_any_shape_has_an_id_of_its_own(
        roots in proptest::collection::vec(proptest::sample::select(ROOTS), 0..4),
        cut in prop_oneof![4 => Just(1_000_usize), 1 => 0..1_000_usize],
    ) {
        let texts: Vec<&str> = roots.iter().map(|xml| &xml[..xml.len() * cut / 1_000]).collect();
        let tables: Vec<(u32, &str)> = (1..).zip(texts.iter().copied()).collect();
        let mut opened = package(&tables, &relationships(""));
        if parts_of(&mut opened).is_none() {
            return Ok(());
        }
        let got = added(package(&tables, &relationships("")), 2);
        let ids: Vec<u32> = got.iter().map(|(_, _, id)| id.parse().unwrap()).collect();
        prop_assert!(0 < ids[0] && ids[0] < ids[1], "{:?}", ids);
        for id in ids {
            let own = format!(r#"id="{id}""#);
            let duplicated = |xml: &&&str| xml.contains(r#"id="2" id="3""#);
            let others = texts.iter().filter(|xml| !duplicated(xml));
            prop_assert!(others.into_iter().all(|xml| !xml.contains(&own)), "{}", own);
        }
    }
}
