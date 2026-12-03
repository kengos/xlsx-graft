//! `sheet_part`: the part and the kind of a sheet of the opened workbook.

use super::{NS, R, Sheet, open_zip, package, zip_raw};
use crate::WriteLimits;
use crate::structure::StructureEdit;
use crate::structure::model::SheetKind;
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::Package;

/// The edit of a workbook of worksheets named `names`, and its package.
fn opened(names: &[&str]) -> (StructureEdit<'static>, Package<Cursor<Vec<u8>>>) {
    let sheets: Vec<Sheet<'_>> = names.iter().map(|name| (*name, "")).collect();
    let mut package = package("", &sheets, "", &[]);
    let edit = StructureEdit::open(
        &mut package,
        &WriteLimits::default(),
        &mut Diagnostics::new(),
    );
    (edit.unwrap().unwrap(), package)
}

/// The name of the part at `index` of the parts of `package`.
fn name_of(package: &Package<Cursor<Vec<u8>>>, index: usize) -> String {
    package.parts()[index].name().as_str().to_owned()
}

#[test]
fn an_opened_sheet_is_found_by_its_name_letter_case_aside() {
    let (edit, package) = opened(&["Alpha", "Beta"]);
    let (part, kind) = edit.sheet_part("bETA").unwrap();
    assert_eq!(kind, SheetKind::Worksheet);
    assert_eq!(name_of(&package, part), "/xl/worksheets/sheet2.xml");
    let (part, _) = edit.sheet_part("Alpha").unwrap();
    assert_eq!(name_of(&package, part), "/xl/worksheets/sheet1.xml");
}

#[test]
fn a_renamed_sheet_is_found_by_its_new_name_and_a_moved_one_keeps_its_part() {
    let (mut edit, package) = opened(&["Alpha", "Beta"]);
    edit.rename_sheet("Alpha", "Gamma").unwrap();
    edit.move_sheet("Gamma", 1).unwrap();
    let (part, kind) = edit.sheet_part("Gamma").unwrap();
    assert_eq!(kind, SheetKind::Worksheet);
    assert_eq!(name_of(&package, part), "/xl/worksheets/sheet1.xml");
    assert_eq!(edit.sheet_part("Alpha"), None);
}

#[test]
fn an_added_sheet_a_deleted_sheet_and_a_name_no_sheet_has_are_none() {
    let (mut edit, _) = opened(&["Alpha", "Beta"]);
    edit.add_sheet("New", None, None).unwrap();
    edit.delete_sheet("Beta").unwrap();
    assert_eq!(edit.sheet_part("New"), None);
    assert_eq!(edit.sheet_part("Beta"), None);
    assert_eq!(edit.sheet_part("Nothing"), None);
}

#[test]
fn a_chartsheet_has_its_kind() {
    let workbook = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="Alpha" sheetId="1" r:id="rId1"/><sheet name="Chart" sheetId="2" r:id="rId2"/></sheets></workbook>"#
    );
    let rels = format!(
        r#"<Relationship Id="rId1" Type="{R}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{R}/chartsheet" Target="chartsheets/sheet2.xml"/>"#
    );
    let chart = "application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml";
    let extra = [("xl/chartsheets/sheet2.xml", chart, "<chartsheet/>")];
    let mut package = open_zip(zip_raw(&workbook, &rels, 1, &extra, ""));
    let opened = StructureEdit::open(
        &mut package,
        &WriteLimits::default(),
        &mut Diagnostics::new(),
    );
    let edit = opened.unwrap().unwrap();
    let (part, kind) = edit.sheet_part("Chart").unwrap();
    assert_eq!(kind, SheetKind::Chartsheet);
    assert_eq!(name_of(&package, part), "/xl/chartsheets/sheet2.xml");
}
