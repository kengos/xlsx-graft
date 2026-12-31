//! The part names of the sheets added that the report of `apply` gives.

use super::{NS, Output, R, package_raw};
use crate::structure::StructureEdit;
use crate::{Link, LinkSource, PackageEdit, PartWriter, WriteError, WriteLimits};
use std::io::Write;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ContentType, Package, PartName};
use xlsx_graft_spool::MemorySpools;

/// A workbook of the sheet `Alpha`, with the worksheet part `sheet1.xml`.
fn package() -> Package<std::io::Cursor<Vec<u8>>> {
    let workbook = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="Alpha" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let rels = format!(
        r#"<Relationship Id="rId1" Type="{R}/worksheet" Target="worksheets/sheet1.xml"/>"#
    );
    package_raw(&workbook, &rels, 1, &[], "")
}

struct Table;

impl PartWriter for Table {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        out.write_all(b"<table/>")?;
        Ok(())
    }
}

/// Applies the calls of `act`: the added sheets the report names, each as
/// (name, part name), and the edit of the package they were applied to.
type Applied = (
    Vec<(String, String)>,
    PackageEdit<'static, std::io::Cursor<Vec<u8>>>,
);

fn applied(act: impl FnOnce(&mut StructureEdit<'static>)) -> Applied {
    let mut package = package();
    let mut diagnostics = Diagnostics::new();
    let mut edit = StructureEdit::open(&mut package, &WriteLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    act(&mut edit);
    let mut package_edit = PackageEdit::new(package);
    let report = edit.apply(&mut package_edit).unwrap();
    let added = (report.added_sheets().iter())
        .map(|added| (added.sheet().to_owned(), added.part().to_string()))
        .collect();
    (added, package_edit)
}

fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
    (all.iter())
        .map(|(sheet, part)| ((*sheet).to_owned(), (*part).to_owned()))
        .collect()
}

#[test]
fn each_sheet_added_and_still_there_is_named_with_its_part_in_the_order_of_the_sheets() {
    let (added, _) = applied(|edit| {
        edit.add_sheet("Beta", None, None).unwrap();
        edit.add_sheet("Gone", None, None).unwrap();
        edit.add_sheet("First", Some(0), None).unwrap();
        // The name is the last one, and a sheet deleted is not named.
        edit.rename_sheet("Beta", "Renamed").unwrap();
        edit.delete_sheet("Gone").unwrap();
    });
    let expected = pairs(&[
        ("First", "/xl/worksheets/sheet2.xml"),
        ("Renamed", "/xl/worksheets/sheet3.xml"),
    ]);
    assert_eq!(added, expected);
}

#[test]
fn no_sheet_added_is_none_named() {
    let (added, _) = applied(|edit| edit.rename_sheet("Alpha", "Beta").unwrap());
    assert_eq!(added, pairs(&[]));
}

#[test]
fn a_part_can_be_added_with_a_link_from_the_part_the_report_names() {
    let mut package = package();
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let mut edit = StructureEdit::open(&mut package, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    edit.add_sheet("Beta", None, None).unwrap();
    let mut package_edit = PackageEdit::new(package);
    let report = edit.apply(&mut package_edit).unwrap();
    let sheet = report.added_sheets()[0].part().clone();
    let link = Link {
        source: LinkSource::Part(sheet),
        rel_type: format!("{R}/table"),
    };
    let id = package_edit
        .add(
            PartName::parse("/xl/tables/table1.xml").unwrap(),
            ContentType::parse("application/xml").unwrap(),
            Box::new(Table),
            Some(link),
        )
        .unwrap();
    assert_eq!(id.as_deref(), Some("rId1"));
    let bytes = package_edit
        .finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    assert!(diagnostics.records().is_empty());
    let output = Output { bytes };
    let rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{R}/table\" Target=\"../tables/table1.xml\"/></Relationships>"
    );
    assert_eq!(
        output
            .part("/xl/worksheets/_rels/sheet2.xml.rels")
            .unwrap(),
        rels
    );
}
