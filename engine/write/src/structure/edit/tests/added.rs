//! The report of `apply` names each sheet added and the part it was written
//! to, which a caller can link further parts from.

use super::{open_zip, zip};
use crate::structure::{StructureEdit, StructureReport};
use crate::{Link, LinkSource, PackageEdit, PartWriter, WriteError, WriteLimits};
use std::io::{Cursor, Write};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ContentType, Package, PartName};
use xlsx_graft_spool::MemorySpools;

/// The edit of the package of worksheets `Alpha` and `Beta` after `act`,
/// applied: the `PackageEdit` and the report.
fn applied(
    act: impl FnOnce(&mut StructureEdit<'static>),
) -> (PackageEdit<'static, Cursor<Vec<u8>>>, StructureReport) {
    let mut package: Package<_> = open_zip(zip("", &[("Alpha", ""), ("Beta", "")], "", &[]));
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let opened = StructureEdit::open(&mut package, &limits, &mut diagnostics);
    let mut edit = opened.unwrap().unwrap();
    act(&mut edit);
    let mut package_edit = PackageEdit::new(package);
    let report = edit.apply(&mut package_edit).unwrap();
    (package_edit, report)
}

/// Each sheet added of `report`: its name and the name of its part.
fn added(report: &StructureReport) -> Vec<(&str, &str)> {
    (report.added_sheets().iter())
        .map(|sheet| (sheet.name(), sheet.part().as_str()))
        .collect()
}

#[test]
fn an_edit_that_adds_no_sheet_reports_none() {
    let (_, report) = applied(|edit| edit.rename_sheet("Alpha", "Gamma").unwrap());
    assert_eq!(added(&report), []);
}

#[test]
fn the_sheets_added_are_reported_under_their_last_names_in_the_order_of_the_workbook() {
    let (_, report) = applied(|edit| {
        edit.add_sheet("New", None, None).unwrap();
        edit.add_sheet("Gone", None, None).unwrap();
        edit.add_sheet("First", Some(0), None).unwrap();
        edit.delete_sheet("Gone").unwrap();
        edit.rename_sheet("New", "Renamed").unwrap();
    });
    assert_eq!(
        added(&report),
        [
            ("First", "/xl/worksheets/sheet3.xml"),
            ("Renamed", "/xl/worksheets/sheet4.xml"),
        ]
    );
    assert_eq!((report.kept().len(), report.omitted()), (0, 0));
}

/// A part written as `<table/>`.
struct Table;

impl PartWriter for Table {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        out.write_all(b"<table/>")?;
        Ok(())
    }
}

#[test]
fn a_part_can_be_linked_from_the_part_reported_for_a_sheet_added() {
    let (mut edit, report) = applied(|edit| edit.add_sheet("New", None, None).unwrap());
    let sheet = report.added_sheets()[0].part().clone();
    let link = Link {
        source: LinkSource::Part(sheet),
        rel_type: "urn:table".to_owned(),
    };
    let id = edit
        .add(
            PartName::parse("/xl/tables/table1.xml").unwrap(),
            ContentType::parse("application/xml").unwrap(),
            Box::new(Table),
            Some(link),
        )
        .unwrap();
    assert_eq!(id.as_deref(), Some("rId1"));
    let bytes = edit
        .finish(
            Vec::new(),
            &mut MemorySpools,
            &WriteLimits::default(),
            &mut Diagnostics::new(),
        )
        .unwrap()
        .unwrap();
    let mut archive = crate::tests::open(bytes);
    let index = (archive.entries().iter())
        .position(|entry| entry.name() == b"xl/worksheets/_rels/sheet3.xml.rels")
        .unwrap();
    assert_eq!(
        String::from_utf8(crate::tests::read(&mut archive, index)).unwrap(),
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"<Relationship Id="rId1" Type="urn:table" Target="../tables/table1.xml"/>"#,
            "</Relationships>",
        )
    );
}
