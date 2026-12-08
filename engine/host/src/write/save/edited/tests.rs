//! `edited`: which error a save returns when more than one step fails.

use super::edited;
use crate::report::Failure;
use crate::write::book::Edits;
use crate::write::op::Properties;
use crate::write::stop::{Extra, Stop};
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use std::io::Cursor;
use xlsx_graft_cell::DateTime;
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_style::Style;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::metadata::DynamicArray;
use xlsx_graft_write::sheet::SheetEdit;
use xlsx_graft_write::structure::StructureEdit;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SHEET: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
const PART: &str = "/xl/worksheets/sheet1.xml";

/// A workbook of the worksheets `A` (the part `PART`) and `B`, whose package
/// relationship to the core properties part targets
/// `https://example.com/core.xml`, outside the package.
fn package_with_external_core_properties() -> Package<Cursor<Vec<u8>>> {
    package_with_parts(&[])
}

/// As [`package_with_external_core_properties`], with the parts `extra`
/// (name and content) added to the package.
fn package_with_parts(extra: &[(&str, &str)]) -> Package<Cursor<Vec<u8>>> {
    let core =
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
    let main = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/><Relationship Id="rId2" Type="{core}" Target="https://example.com/core.xml" TargetMode="External"/></Relationships>"#
    );
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="A" sheetId="1" r:id="rId1"/><sheet name="B" sheetId="2" r:id="rId2"/></sheets></workbook>"#
    );
    let book_rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{R}/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#
    );
    let part = |name: &str, kind: &str| {
        format!(
            r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.{kind}+xml"/>"#
        )
    };
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{}{}</Types>"#,
        part("xl/workbook.xml", "sheet.main"),
        part("xl/worksheets/sheet1.xml", "worksheet"),
        part("xl/worksheets/sheet2.xml", "worksheet"),
    );
    let mut entries = vec![
        ("[Content_Types].xml", types.as_str()),
        ("_rels/.rels", main.as_str()),
        ("xl/workbook.xml", book.as_str()),
        ("xl/_rels/workbook.xml.rels", book_rels.as_str()),
        ("xl/worksheets/sheet1.xml", SHEET),
        ("xl/worksheets/sheet2.xml", SHEET),
    ];
    entries.extend(extra);
    let bytes = crate::support::zip(&entries);
    let mut diagnostics = Diagnostics::new();
    let opened = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics);
    opened.unwrap().unwrap()
}

/// The edits of a save that freezes the first row of the worksheet `A`
/// (`PART`), after deleting `A` when `deleted` is true.
fn edits(deleted: bool) -> Edits<Cursor<Vec<u8>>> {
    let mut package = package_with_external_core_properties();
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut structure = StructureEdit::open(&mut package, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    if deleted {
        structure.delete_sheet("A").unwrap();
    }
    let part = PartName::parse(PART).unwrap();
    let mut sheet = SheetEdit::open(&mut package, &part, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    sheet.freeze_panes(1, 0).unwrap();
    Edits {
        package,
        structure: Some(structure),
        sheet_edits: vec![sheet],
        cached: Vec::new(),
        arrays: None,
    }
}

/// The error of `edited` for `edits`, with the dates of the `save` on line 5
/// set.
fn stop_of(edits: Edits<Cursor<Vec<u8>>>) -> Stop {
    stop_with_styles(edits, Styles::default())
}

/// As [`stop_of`], with the cell formats `styles` holds.
fn stop_with_styles(edits: Edits<Cursor<Vec<u8>>>, styles: Styles) -> Stop {
    let modified = DateTime::from_iso("2026-01-02T03:04:05").ok();
    let properties = Properties {
        created: None,
        modified,
    };
    let limits = WriteLimits::default();
    match edited(edits, styles, properties, 5, &limits) {
        Ok(_) => panic!("not an error"),
        Err(stop) => stop,
    }
}

#[test]
fn the_dates_of_a_workbook_that_refuses_them_are_refused_when_no_earlier_step_fails() {
    let Stop::Refused(refused) = stop_of(edits(false)) else {
        panic!("not refused");
    };
    assert_eq!(
        (
            refused.line,
            refused.op.as_str(),
            refused.pointer.as_str(),
            refused.reason,
            refused.hint.as_str(),
            refused.extra,
        ),
        (
            5,
            "save",
            "/properties",
            OpRefusal::CorePropertiesExternal,
            "https://example.com/core.xml",
            Extra::default(),
        ),
    );
}

#[test]
fn the_engine_failure_of_a_worksheet_edit_comes_before_the_refusal_of_the_dates() {
    let Stop::Failed(failure) = stop_of(edits(true)) else {
        panic!("not failed");
    };
    assert_eq!(
        failure,
        Failure::io(format!("the package has no part {PART}"))
    );
}

/// The failure of `edited` for `edits`, which must fail with an engine
/// failure and not a refusal.
fn failure_of(edits: Edits<Cursor<Vec<u8>>>) -> Failure {
    let Stop::Failed(failure) = stop_of(edits) else {
        panic!("not failed");
    };
    failure
}

/// The metadata of dynamic arrays of a workbook that has no metadata part:
/// it adds `/xl/metadata.xml`, which fails in a package that has one.
fn metadata_to_add() -> DynamicArray {
    let mut package = package_with_external_core_properties();
    let opened = DynamicArray::open(
        &mut package,
        &WriteLimits::default(),
        &mut Diagnostics::new(),
    );
    opened.unwrap().unwrap()
}

#[test]
fn the_failure_to_remove_cached_values_comes_before_the_failure_of_the_metadata_and_the_dates() {
    let mut edits = edits(false);
    let name = PartName::parse("/xl/worksheets/missing.xml").unwrap();
    edits.cached = vec![name];
    edits.arrays = Some(metadata_to_add());
    assert_eq!(
        failure_of(edits),
        Failure::io("the package has no part /xl/worksheets/missing.xml".to_owned())
    );
}

#[test]
fn the_failure_of_the_metadata_comes_before_the_refusal_of_the_dates() {
    let mut edits = edits(false);
    edits.package = package_with_parts(&[("xl/metadata.xml", "<metadata/>")]);
    edits.structure = None;
    edits.sheet_edits = Vec::new();
    edits.arrays = Some(metadata_to_add());
    assert_eq!(
        failure_of(edits),
        Failure::io(
            "the name /xl/metadata.xml is the same part as a name of the package, or a folder of one, or in a folder of one"
                .to_owned()
        )
    );
}

/// The styles of a workbook that has no styles part, with one cell format
/// used: writing them adds `/xl/styles.xml`, which fails in a package that
/// has a part of that name.
fn styles_to_add() -> Styles {
    let mut package = package_with_external_core_properties();
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let mut open = Open {
        package: &mut package,
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 3,
        op: "rows",
    };
    let mut styles = Styles::default();
    styles
        .declare("Money", Style::number_format("0.00"))
        .unwrap();
    assert!(matches!(styles.resolve("Money", &mut open), Ok(Some(_))));
    styles
}

#[test]
fn the_failure_of_the_styles_part_comes_before_the_failure_of_the_metadata() {
    let mut edits = edits(false);
    edits.package = package_with_parts(&[
        ("xl/styles.xml", "<styleSheet/>"),
        ("xl/metadata.xml", "<metadata/>"),
    ]);
    edits.structure = None;
    edits.sheet_edits = Vec::new();
    edits.arrays = Some(metadata_to_add());
    let Stop::Failed(failure) = stop_with_styles(edits, styles_to_add()) else {
        panic!("not failed");
    };
    assert_eq!(
        failure,
        Failure::io(
            "the name /xl/styles.xml is the same part as a name of the package, or a folder of one, or in a folder of one"
                .to_owned()
        )
    );
}
