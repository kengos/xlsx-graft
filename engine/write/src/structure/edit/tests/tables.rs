//! `add_table_name`, the names it refuses and gives back, and
//! `table_parts`: the part names, the `id`s and the relationships of the
//! tables added.

use super::rewrite::{STRICT_NS, STRICT_R};
use super::{NS, R, TABLE, defined, open, package, package_raw};
use crate::sheet::CellRange;
use crate::structure::{DefinedNameFault, StructureEdit, StructureError};
use crate::table::NewTable;
use crate::{PackageEdit, WriteError, WriteLimits};
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName, Target};
use xlsx_graft_spool::MemorySpools;

/// A table of one column named `name`.
fn table(name: &str) -> NewTable {
    NewTable {
        name: name.to_owned(),
        range: CellRange::parse("A1:A2").unwrap(),
        columns: vec!["C".to_owned()],
        style: None,
        filter_buttons: false,
    }
}

/// Opens `package`, deletes the sheets `deleted`, applies the edit, and adds a
/// table for each of `sheets`, the part names of their sheets. Gives each
/// table as its part's name, its part's text up to `name`, and the
/// relationship to it (its sheet, its `Id` and its type), in the order of the
/// written package's relationships.
fn added(
    mut package: Package<Cursor<Vec<u8>>>,
    deleted: &[&str],
    sheets: &[&str],
) -> Vec<(String, String, String)> {
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let opened = StructureEdit::open(&mut package, &limits, &mut diagnostics);
    let mut edit = opened.unwrap().unwrap();
    for sheet in deleted {
        edit.delete_sheet(sheet).unwrap();
    }
    let mut parts = edit.table_parts();
    let mut package_edit = PackageEdit::new(package);
    edit.apply(&mut package_edit).unwrap();
    let mut ids = Vec::new();
    for sheet in sheets {
        let sheet = PartName::parse(sheet).unwrap();
        let id = parts.add(&mut package_edit, &sheet, table("T")).unwrap();
        ids.push((sheet.to_string(), id));
    }
    let bytes = package_edit.finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics);
    let bytes = Cursor::new(bytes.unwrap().unwrap());
    let mut package = Package::open(bytes, &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    assert!(!diagnostics.has_errors());
    let mut found = Vec::new();
    for (sheet, id) in ids {
        let relationships = package.part(&sheet).unwrap().relationships();
        let relationship = relationships.iter().find(|r| r.id() == id).unwrap();
        let kind = relationship.rel_type().to_owned();
        let Target::Internal(index) = *relationship.target() else {
            panic!("the table is a part");
        };
        let part = &package.parts()[index];
        let name = part.name().to_string();
        assert_eq!(part.content_type().unwrap().essence(), TABLE);
        let limit = xlsx_graft_diagnostics::Limit::default_of(1 << 20);
        let text = package.read_xml_part(index, limit, &mut diagnostics);
        let text = String::from_utf8(text.unwrap().unwrap()).unwrap();
        let root = text.split_once(" name=").unwrap().0;
        let root = root.split_once("?>\n").unwrap().1.to_owned();
        found.push((name, root, format!("{sheet} {id} {kind}")));
    }
    found
}

const FIRST: &str = "/xl/worksheets/sheet1.xml";
const SECOND: &str = "/xl/worksheets/sheet2.xml";

#[test]
fn a_table_takes_the_least_part_number_and_the_least_id_that_are_free() {
    let part = |id: &str| format!(r#"<table xmlns="{NS}" id="{id}" name="A" displayName="A"/>"#);
    let (one, spaced, wrong) = (part("1"), part(" 3 "), part("-2"));
    let extra = [
        ("xl/tables/table2.xml", TABLE, one.as_str()),
        ("xl/tables/table9.xml", TABLE, spaced.as_str()),
        ("xl/tables/other.xml", TABLE, wrong.as_str()),
    ];
    let package = package("", &[("A", ""), ("B", "")], "", &extra);
    let root = |id: u32| format!(r#"<table xmlns="{NS}" id="{id}""#);
    assert_eq!(
        added(package, &[], &[SECOND, FIRST, SECOND]),
        [
            (
                "/xl/tables/table1.xml".to_owned(),
                root(2),
                format!("{SECOND} rId1 {R}/table")
            ),
            (
                "/xl/tables/table3.xml".to_owned(),
                root(4),
                format!("{FIRST} rId1 {R}/table")
            ),
            (
                "/xl/tables/table4.xml".to_owned(),
                root(5),
                format!("{SECOND} rId2 {R}/table")
            ),
        ]
    );
}

#[test]
fn the_part_number_and_the_id_of_a_table_of_a_deleted_sheet_are_not_used_again() {
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/table" Target="../tables/table1.xml"/></Relationships>"#
    );
    let text = format!(r#"<table xmlns="{NS}" id="1" name="A" displayName="A"/>"#);
    let extra = [
        ("xl/worksheets/_rels/sheet1.xml.rels", "", rels.as_str()),
        ("xl/tables/table1.xml", TABLE, text.as_str()),
    ];
    let package = package("", &[("A", ""), ("B", "")], "", &extra);
    assert_eq!(
        added(package, &["A"], &[SECOND]),
        [(
            "/xl/tables/table2.xml".to_owned(),
            format!(r#"<table xmlns="{NS}" id="2""#),
            format!("{SECOND} rId1 {R}/table")
        )]
    );
}

#[test]
fn a_table_of_a_strict_workbook_has_the_strict_namespace_and_relationship_type() {
    let text = format!(
        r#"<workbook xmlns="{STRICT_NS}" xmlns:r="{STRICT_R}"><sheets><sheet name="A" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let rels = format!(
        r#"<Relationship Id="rId1" Type="{STRICT_R}/worksheet" Target="worksheets/sheet1.xml"/>"#
    );
    assert_eq!(
        added(package_raw(&text, &rels, 1, &[], ""), &[], &[FIRST]),
        [(
            "/xl/tables/table1.xml".to_owned(),
            format!(r#"<table xmlns="{STRICT_NS}" id="1""#),
            format!("{FIRST} rId1 {STRICT_R}/table")
        )]
    );
}

#[test]
fn a_sheet_whose_relationships_cannot_be_read_gets_no_table() {
    let extra = [("xl/worksheets/_rels/sheet1.xml.rels", "", "<Relationships")];
    let mut package = package("", &[("A", "")], "", &extra);
    let mut diagnostics = Diagnostics::new();
    let edit = StructureEdit::open(&mut package, &WriteLimits::default(), &mut diagnostics);
    let mut parts = edit.unwrap().unwrap().table_parts();
    let mut edit = PackageEdit::new(package);
    let got = parts.add(&mut edit, &PartName::parse(FIRST).unwrap(), table("T"));
    assert!(matches!(got, Err(WriteError::RelationshipsUnknown { .. })));
}

/// The edit of a workbook of the sheets `A` and `B` with the defined names
/// `Total`, of the workbook, and `Area`, of the sheet `B`, and a table named
/// `Items` whose display name is `Shown_x0041_`.
fn named() -> StructureEdit<'static> {
    let names = defined(&[("Tot_x0061_l", "", "1"), ("Area", "1", "2")]);
    let text = format!(r#"<table xmlns="{NS}" id="1" name="Items" displayName="Shown_x0041_"/>"#);
    let extra = [("xl/tables/table1.xml", TABLE, text.as_str())];
    let mut package = package("", &[("A", ""), ("B", "")], &names, &extra);
    let mut diagnostics = Diagnostics::new();
    let edit = StructureEdit::open(&mut package, &WriteLimits::default(), &mut diagnostics);
    edit.unwrap().unwrap()
}

#[test]
fn a_table_name_that_a_table_or_a_defined_name_has_is_refused() {
    let mut edit = named();
    edit.add_table_name("a", "Sales").unwrap();
    for (name, other) in [
        ("ITEMS", "Items"),
        ("showna", "ShownA"),
        ("total", "Total"),
        ("AREA", "Area"),
        ("sALES", "Sales"),
    ] {
        assert_eq!(
            edit.add_table_name("B", name),
            Err(StructureError::TableNameTaken {
                name: name.to_owned(),
                other: other.to_owned(),
            })
        );
    }
    assert_eq!(
        edit.set_defined_name("SALES", Some("B"), "1"),
        Err(StructureError::DefinedNameTable {
            name: "SALES".to_owned(),
            table: "Sales".to_owned(),
        })
    );
}

#[test]
fn a_table_name_that_breaks_a_rule_of_a_defined_name_is_refused() {
    let mut edit = open(&["A"], "");
    for (name, reason) in [
        ("", DefinedNameFault::Character),
        ("a b", DefinedNameFault::Character),
        ("B3", DefinedNameFault::Reference),
        ("true", DefinedNameFault::Boolean),
        ("_xlfn.A", DefinedNameFault::ReservedPrefix),
        ("_xlnm.Print_Area", DefinedNameFault::BuiltinScope),
    ] {
        assert_eq!(
            edit.add_table_name("A", name),
            Err(StructureError::TableNameInvalid {
                name: name.to_owned(),
                reason,
            })
        );
    }
    assert_eq!(edit.add_table_name("A", &"n".repeat(255)), Ok(()));
    assert_eq!(
        edit.add_table_name("A", &"n".repeat(256)),
        Err(StructureError::TableNameInvalid {
            name: "n".repeat(256),
            reason: DefinedNameFault::TooLong,
        })
    );
    assert_eq!(
        edit.add_table_name("C", "T"),
        Err(StructureError::SheetMissing {
            name: "C".to_owned(),
        })
    );
}

#[test]
fn a_delete_gives_back_the_names_of_the_tables_added_to_the_sheet() {
    let mut edit = open(&["A", "B", "C"], "");
    edit.add_table_name("A", "First").unwrap();
    edit.add_table_name("B", "Second").unwrap();
    edit.rename_sheet("A", "Z").unwrap();
    edit.delete_sheet("Z").unwrap();
    edit.add_table_name("C", "First").unwrap();
    assert_eq!(
        edit.add_table_name("C", "Second"),
        Err(StructureError::TableNameTaken {
            name: "Second".to_owned(),
            other: "Second".to_owned(),
        })
    );
    // The table of a sheet the workbook had keeps its name after a delete.
    let mut edit = named();
    edit.delete_sheet("A").unwrap();
    assert!(edit.add_table_name("B", "Items").is_err());
}
