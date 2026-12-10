//! `SheetEdit::part_cell_formats`: the `s` of the cells of the part as it is
//! read again, what the calls of the edit do not change, where reading stops,
//! and the errors of reading the part.

use super::{NS, SHEET, package, part, sheet, zip};
use crate::sheet::SheetEdit;
use crate::{WriteError, WriteLimits};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use xlsx_graft_cell::{CellRef, CellValue, DateSystem, Written};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package};

const SYSTEM: DateSystem = DateSystem::Compatibility1900;

/// The cells of the A1 references `texts`.
fn cells(texts: &[&str]) -> BTreeSet<CellRef> {
    texts.iter().map(|text| super::at(text)).collect()
}

/// The `s` each cell has, as `A1=3` texts.
fn shown(formats: &BTreeMap<CellRef, u32>) -> Vec<String> {
    let mut found: Vec<String> = (formats.iter())
        .map(|(at, style)| format!("{at}={style}"))
        .collect();
    found.sort();
    found
}

/// The edit of the sheet `xml` and the package it was opened from.
fn opened(xml: &str) -> (SheetEdit, Package<Cursor<Vec<u8>>>) {
    let mut package = package(zip(&[xml], &[]));
    let edit = SheetEdit::open(
        &mut package,
        &part(SHEET),
        &WriteLimits::default(),
        &mut Diagnostics::new(),
    );
    (edit.unwrap().unwrap(), package)
}

/// The `s` of the `asked` cells of the sheet `xml`.
fn read(xml: &str, asked: &[&str]) -> Vec<String> {
    let (edit, mut package) = opened(xml);
    let formats = edit.part_cell_formats(&mut package, &cells(asked));
    shown(&formats.unwrap())
}

#[test]
fn a_cell_has_its_s_or_0_when_it_has_none_and_is_absent_when_the_part_lacks_it() {
    let xml = sheet(concat!(
        r#"<sheetData><row r="1"><c r="A1" s="3"><v>1</v></c><c r="B1"/><c r="C1" s="x"/></row>"#,
        r#"<row r="2"><c r="B2" s="7"/></row><row r="4"><c r="A4" s="9"/></row></sheetData>"#,
    ));
    let got = read(&xml, &["A1", "B1", "C1", "B2", "D2", "A3", "A4", "Z9"]);
    assert_eq!(got, ["A1=3", "A4=9", "B1=0", "B2=7", "C1=0"]);
}

#[test]
fn a_row_or_a_cell_with_no_r_is_the_one_after_the_one_before_it() {
    let xml = sheet(concat!(
        r#"<sheetData><row><c s="1"/><c s="2"/><c r="E1" s="3"/><c s="4"/></row>"#,
        r#"<row r="5"><c s="5"/></row><row><c s="6"/></row></sheetData>"#,
    ));
    let got = read(&xml, &["A1", "B1", "E1", "F1", "A5", "A6"]);
    assert_eq!(got, ["A1=1", "A5=5", "A6=6", "B1=2", "E1=3", "F1=4"]);
}

#[test]
fn only_the_cells_of_the_sheet_data_are_read_whatever_prefix_the_worksheet_has() {
    let xml = format!(
        concat!(
            r#"<x:worksheet xmlns:x="{ns}"><x:other><x:row r="1"><x:c r="A1" s="8"/></x:row></x:other>"#,
            r#"<x:sheetData><x:row r="1"><x:c r="A1" s="2"/><x:ext><x:c r="B1" s="9"/></x:ext>"#,
            r#"<x:c r="C1" s="4"/></x:row></x:sheetData></x:worksheet>"#,
        ),
        ns = NS
    );
    assert_eq!(read(&xml, &["A1", "B1", "C1"]), ["A1=2", "C1=4"]);
}

#[test]
fn the_formats_the_calls_of_the_edit_set_are_not_reflected() {
    let xml = sheet(r#"<sheetData><row r="1"><c r="A1" s="3"/></row></sheetData>"#);
    let (mut edit, mut package) = opened(&xml);
    edit.set_cell_style(super::at("A1"), 9).unwrap();
    let written = edit
        .set_cell(super::at("B1"), &CellValue::Integer(1), Some(5), SYSTEM)
        .unwrap();
    assert_eq!(written, Written::Whole);
    let formats = edit.part_cell_formats(&mut package, &cells(&["A1", "B1"]));
    assert_eq!(shown(&formats.unwrap()), ["A1=3"]);
}

#[test]
fn reading_stops_after_the_last_row_asked_for() {
    let xml = sheet(r#"<sheetData><row r="1"><c r="A1" s="3"/></row></sheetData>"#);
    let (edit, _) = opened(&xml);
    // The same part, with what follows row 1 not well formed.
    let damaged = sheet(r#"<sheetData><row r="1"><c r="A1" s="3"/></row><row r="2"></x>"#);
    let mut other = package(zip(&[&damaged], &[]));
    let formats = edit.part_cell_formats(&mut other, &cells(&["A1"]));
    assert_eq!(shown(&formats.unwrap()), ["A1=3"]);
    let error = edit
        .part_cell_formats(&mut other, &cells(&["A2"]))
        .unwrap_err();
    assert!(matches!(error, WriteError::Invalid(_)), "{error:?}");
}

#[test]
fn no_cell_asked_for_reads_nothing() {
    let xml = sheet("<sheetData/>");
    let (edit, _) = opened(&xml);
    let mut lacking = package(zip(&[], &[]));
    let formats = edit.part_cell_formats(&mut lacking, &BTreeSet::new());
    assert!(formats.unwrap().is_empty());
}

#[test]
fn a_package_that_lacks_the_part_is_an_error() {
    let xml = sheet("<sheetData/>");
    let (edit, _) = opened(&xml);
    let mut lacking = package(zip(&[], &[]));
    let error = edit
        .part_cell_formats(&mut lacking, &cells(&["A1"]))
        .unwrap_err();
    assert!(
        matches!(&error, WriteError::PartMissing { name } if name == SHEET),
        "{error:?}"
    );
}

#[test]
fn a_part_that_is_not_well_formed_is_an_invalid_part_error() {
    let xml = sheet("<sheetData/>");
    let (edit, _) = opened(&xml);
    let damaged = format!(r#"<worksheet xmlns="{NS}"><sheetData><row r="1"></x>"#);
    let mut other = package(zip(&[&damaged], &[]));
    let error = edit
        .part_cell_formats(&mut other, &cells(&["A1"]))
        .unwrap_err();
    assert!(matches!(error, WriteError::Invalid(_)), "{error:?}");
}

#[test]
fn a_part_the_zip_cannot_read_is_an_io_error() {
    let xml = sheet("<sheetData/>");
    let (edit, _) = opened(&xml);
    let mut bytes = zip(&[&xml], &[]);
    // An unsupported compression method (99) in the local header and the
    // central directory entry of the sheet.
    let name = b"xl/worksheets/sheet1.xml";
    for at in 0..bytes.len() - name.len() {
        if &bytes[at..at + name.len()] != name {
            continue;
        }
        let (local, central) = (at.saturating_sub(30), at.saturating_sub(46));
        if bytes[local..local + 4] == *b"PK\x03\x04" {
            bytes[local + 8] = 99;
        }
        if bytes[central..central + 4] == *b"PK\x01\x02" {
            bytes[central + 10] = 99;
        }
    }
    // `package` refuses a package that has a diagnostic.
    let opened = Package::open(
        Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    );
    let mut other = opened.unwrap().unwrap();
    let error = edit
        .part_cell_formats(&mut other, &cells(&["A1"]))
        .unwrap_err();
    assert!(matches!(&error, WriteError::Io(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "writing the zip failed: the part /xl/worksheets/sheet1.xml cannot be read"
    );
}

#[test]
fn a_row_of_an_element_that_is_not_the_sheet_data_neither_ends_reading_nor_is_read() {
    // `sheetPr` has a `row` past the last row asked for, and a child that
    // is not a `row` with an `r` past it; neither is read as a row of the
    // sheet.
    let xml = sheet(concat!(
        r#"<sheetPr><row r="99"/><tabColor r="99"/></sheetPr>"#,
        r#"<sheetData><row r="1"><c r="A1" s="3"/></row></sheetData>"#,
    ));
    assert_eq!(read(&xml, &["A1"]), ["A1=3"]);
}

#[test]
fn an_element_of_the_sheet_data_that_is_not_a_row_is_not_read_as_a_row() {
    let xml = sheet(r#"<sheetData><other r="99"/><row r="1"><c r="A1" s="3"/></row></sheetData>"#);
    assert_eq!(read(&xml, &["A1"]), ["A1=3"]);
}

#[test]
fn a_row_in_an_element_after_the_sheet_data_is_not_read() {
    // The `row` in `extLst` is not a row of the `sheetData`, which is closed.
    let xml = sheet(concat!(
        r#"<sheetData><row r="1"><c r="A1" s="2"/></row></sheetData>"#,
        r#"<extLst><row r="1"><c r="A1" s="9"/></row></extLst>"#,
    ));
    assert_eq!(read(&xml, &["A1"]), ["A1=2"]);
    // The same after a `sheetData` that is empty (a start and end tag in one).
    let empty = sheet(concat!(
        r#"<sheetData/>"#,
        r#"<extLst><row r="1"><c r="A1" s="9"/></row></extLst>"#,
    ));
    assert_eq!(read(&empty, &["A1"]), Vec::<String>::new());
}
