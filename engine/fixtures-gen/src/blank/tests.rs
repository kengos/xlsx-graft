//! The workbooks `blank` writes, read back with `xlsx-graft-read`, and the
//! command lines and failures `run` returns an error for: the sheets and
//! values of each workbook, the `sheetFormatPr` of each, and the order of
//! the zip's entries.

use super::styled::{part, write_modified};
use super::{MODIFIED, STYLED, create};
use crate::tests::Refuses;
use crate::{FixturesGenError, run};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits as PackageLimits, ZipArchive, ZipLimits};
use xlsx_graft_read::{Book, ReadLimits, Row as ReadRow, Value};
use xlsx_graft_spool::{MemorySpools, TempFiles};
use xlsx_graft_write::blank::{self, Defaults};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{PackageEdit, WriteLimits};

/// The workbooks `blank` writes, and the `sheetFormatPr` of each first
/// worksheet (none for `blank-font.xlsx`, whose font alone is given).
const BOOKS: [(&str, Option<&str>); 6] = [
    (
        "blank.xlsx",
        Some(r#"<sheetFormatPr defaultRowHeight="15"/>"#),
    ),
    (
        "blank-created.xlsx",
        Some(r#"<sheetFormatPr defaultRowHeight="15"/>"#),
    ),
    ("blank-font.xlsx", None),
    (
        "blank-row-height.xlsx",
        Some(r#"<sheetFormatPr defaultRowHeight="20" customHeight="1"/>"#),
    ),
    (
        "blank-styled.xlsx",
        Some(r#"<sheetFormatPr defaultRowHeight="15"/>"#),
    ),
    (
        "blank-modified.xlsx",
        Some(r#"<sheetFormatPr defaultRowHeight="15"/>"#),
    ),
];

fn args(words: &[&Path]) -> Vec<OsString> {
    words
        .iter()
        .map(|word| word.as_os_str().to_owned())
        .collect()
}

/// Runs `blank` into `dir`, returning what it printed.
fn write_books(dir: &Path) -> String {
    let mut out = Vec::new();
    run(&args(&[Path::new("blank"), dir]), &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The sheets' names and, of the first sheet, each row's columns A and B as
/// `Debug` prints them, with the codes of the diagnostics.
fn read_back(path: &Path) -> (Vec<String>, Vec<(String, String)>, Vec<String>) {
    let bytes = fs::read(path).unwrap();
    let mut diagnostics = Diagnostics::new();
    let book = Book::open(
        Cursor::new(bytes),
        &PackageLimits::default(),
        &ReadLimits::default(),
        &mut TempFiles::new(),
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    let mut read_rows = book.rows(0).unwrap();
    let mut row = ReadRow::new();
    let mut rows = Vec::new();
    while read_rows.next_row(&mut row, &mut diagnostics).unwrap() {
        let mut values = row.values();
        let a = format!("{:?}", values.next().unwrap());
        let b = format!("{:?}", values.next().unwrap_or(Value::Empty));
        rows.push((a, b));
    }
    let sheets = book.sheets().iter().map(|s| s.name().to_owned()).collect();
    let codes = (diagnostics.records().iter())
        .map(|r| r.diagnostic.code().as_str().to_owned())
        .collect();
    (sheets, rows, codes)
}

/// The names of the entries of the workbook at `path`, and the text of each
/// entry whose name starts with `xl/worksheets/`.
fn entries(path: &Path) -> (Vec<String>, Vec<String>) {
    let bytes = fs::read(path).unwrap();
    let mut diagnostics = Diagnostics::new();
    let mut archive = ZipArchive::open(Cursor::new(bytes), &ZipLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let names: Vec<String> = (archive.entries().iter())
        .map(|entry| String::from_utf8(entry.name().to_vec()).unwrap())
        .collect();
    let mut sheets = Vec::new();
    for (index, name) in names.iter().enumerate() {
        if name.starts_with("xl/worksheets/") && name.ends_with(".xml") {
            let mut entry = archive
                .open_entry(index, &mut diagnostics)
                .unwrap()
                .unwrap();
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            sheets.push(text);
        }
    }
    assert!(diagnostics.records().is_empty());
    (names, sheets)
}

#[test]
fn run_prints_the_path_of_each_workbook_written_in_order_into_a_directory_it_creates() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("nested").join("blank");
    let printed = write_books(&nested);
    let expected: String = BOOKS
        .iter()
        .map(|(name, _)| format!("{}\n", nested.join(name).display()))
        .collect();
    assert_eq!(printed, expected);
}

#[test]
fn the_built_in_workbook_is_written_as_it_is_with_one_empty_sheet_named_sheet1() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    let path = dir.path().join("blank.xlsx");
    let (sheets, rows, codes) = read_back(&path);
    assert_eq!(sheets, ["Sheet1"]);
    assert!(rows.is_empty());
    assert!(codes.is_empty(), "{codes:?}");
    let (names, _) = entries(&path);
    assert_eq!(names[0], "[Content_Types].xml");
}

#[test]
fn each_created_workbook_has_the_sheets_sheet1_and_data_and_the_rows_of_the_first() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    for (name, _) in &BOOKS[1..] {
        let path = dir.path().join(name);
        let (sheets, rows, codes) = read_back(&path);
        assert_eq!(sheets, ["Sheet1", "Data"], "{name}");
        assert!(codes.is_empty(), "{name}: {codes:?}");
        let text = |a: &str, b: Value| (format!("{:?}", Value::String(a)), format!("{b:?}"));
        assert_eq!(
            rows,
            [
                text("name", Value::String("value")),
                text("a string", Value::String("text")),
                text("a number", Value::Number(12.5)),
                text("a boolean", Value::Bool(true)),
            ],
            "{name}"
        );
        let (names, _) = entries(&path);
        assert_eq!(names[0], "[Content_Types].xml", "{name}");
    }
}

#[test]
fn each_workbook_has_the_sheet_format_pr_of_its_defaults_on_its_first_worksheet_alone_and_blank_font_xlsx_has_no_sheet_format_pr()
 {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    for (name, element) in BOOKS {
        let (_, sheets) = entries(&dir.path().join(name));
        if let Some(element) = element {
            let with = sheets.iter().filter(|s| s.contains(element)).count();
            assert_eq!(with, 1, "{name}: {sheets:?}");
        }
        let any = sheets
            .iter()
            .filter(|s| s.contains("sheetFormatPr"))
            .count();
        assert_eq!(any, usize::from(element.is_some()), "{name}");
    }
}

#[test]
fn the_first_sheet_of_each_created_workbook_has_a_dimension_of_its_cells() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    for (name, element) in &BOOKS[1..] {
        let (_, sheets) = entries(&dir.path().join(name));
        let dimensions: Vec<&String> = (sheets.iter())
            .filter(|s| s.contains(r#"<dimension ref="A1:B4"/>"#))
            .collect();
        assert_eq!(dimensions.len(), 1, "{name}: {sheets:?}");
        // The `dimension` comes before the `sheetFormatPr` when the
        // defaults have one (ECMA-376-1:2016 §18.3.1.99).
        let format = dimensions[0].find("<sheetFormatPr");
        assert_eq!(format.is_some(), element.is_some(), "{name}");
        let dimension = dimensions[0].find("<dimension");
        assert!(
            format.is_none_or(|format| dimension < Some(format)),
            "{name}"
        );
    }
}

#[test]
fn run_without_exactly_one_directory_returns_the_usage_error() {
    let mut out = Vec::new();
    for words in [
        &[Path::new("blank")][..],
        &[Path::new("blank"), Path::new("a"), Path::new("b")],
    ] {
        let error = run(&args(words), &mut out).unwrap_err();
        assert!(matches!(error, FixturesGenError::Usage), "{error}");
        assert_eq!(error.exit_status(), 2);
    }
    assert!(out.is_empty());
}

#[test]
fn run_returns_an_io_error_for_a_directory_that_is_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    File::create(&file).unwrap();
    let error = run(&args(&[Path::new("blank"), &file]), &mut Vec::new()).unwrap_err();
    assert!(matches!(&error, FixturesGenError::Io { path, .. } if *path == file));
    assert_eq!(error.exit_status(), 1);
}

#[test]
fn run_returns_a_blank_error_for_a_workbook_that_cannot_be_written_to_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let taken = dir.path().join("blank.xlsx");
    fs::create_dir(&taken).unwrap();
    fs::write(taken.join("file"), b"x").unwrap();
    let error = run(&args(&[Path::new("blank"), dir.path()]), &mut Vec::new()).unwrap_err();
    assert!(matches!(&error, FixturesGenError::Blank { path, .. } if *path == taken));
    assert_eq!(error.exit_status(), 1);
    assert!(
        error
            .to_string()
            .starts_with(&format!("{}: ", taken.display()))
    );
}

#[test]
fn run_returns_an_output_error_when_writing_a_path_to_the_output_fails() {
    let dir = tempfile::tempdir().unwrap();
    let error = run(&args(&[Path::new("blank"), dir.path()]), &mut Refuses).unwrap_err();
    assert!(matches!(error, FixturesGenError::Output(_)));
    assert_eq!(error.exit_status(), 1);
}

#[test]
fn the_create_procedure_gives_the_first_name_and_data_whether_or_not_it_collides() {
    for first in ["Sheet1", "sheet1", "Other"] {
        let defaults = Defaults::default();
        let limits = WriteLimits::default();
        let mut diagnostics = Diagnostics::new();
        let mut package = blank::package(&defaults).unwrap();
        let mut structure = StructureEdit::open(&mut package, &limits, &mut diagnostics)
            .unwrap()
            .unwrap();
        create(&mut structure, &defaults, first, None).unwrap();
        let mut edit = PackageEdit::new(package);
        structure.apply(&mut edit).unwrap();
        let finished = edit.finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics);
        let bytes = finished.unwrap().unwrap();
        let book = Book::open(
            Cursor::new(bytes),
            &PackageLimits::default(),
            &ReadLimits::default(),
            &mut TempFiles::new(),
            &mut diagnostics,
        )
        .unwrap()
        .unwrap();
        let names: Vec<&str> = book.sheets().iter().map(|s| s.name()).collect();
        assert_eq!(names, [first, "Data"]);
    }
}

#[test]
fn each_workbook_has_the_font_of_its_defaults_in_its_styles_part() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    let fonts = [
        ("blank.xlsx", "Calibri"),
        ("blank-created.xlsx", "Calibri"),
        ("blank-font.xlsx", "Yu Gothic"),
        ("blank-row-height.xlsx", "Yu Gothic"),
    ];
    for (name, font) in fonts {
        let bytes = fs::read(dir.path().join(name)).unwrap();
        let mut diagnostics = Diagnostics::new();
        let mut archive =
            ZipArchive::open(Cursor::new(bytes), &ZipLimits::default(), &mut diagnostics)
                .unwrap()
                .unwrap();
        let index = archive.position(b"xl/styles.xml").unwrap();
        let mut entry = archive
            .open_entry(index, &mut diagnostics)
            .unwrap()
            .unwrap();
        let mut text = String::new();
        entry.read_to_string(&mut text).unwrap();
        let element = format!(r#"<font><sz val="11"/><name val="{font}"/></font>"#);
        assert!(text.contains(&element), "{name}: {text}");
    }
}

/// The text of the entry `name` of the workbook at `path`, `None` when the
/// workbook has no such entry.
fn entry_text(path: &Path, name: &str) -> Option<String> {
    let bytes = fs::read(path).unwrap();
    let mut diagnostics = Diagnostics::new();
    let mut archive = ZipArchive::open(Cursor::new(bytes), &ZipLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let index = archive.position(name.as_bytes())?;
    let mut entry = archive
        .open_entry(index, &mut diagnostics)
        .unwrap()
        .unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    Some(text)
}

#[test]
fn the_styled_workbooks_have_their_styles_in_styles2_and_none_in_styles() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    for name in [STYLED, MODIFIED] {
        let path = dir.path().join(name);
        assert_eq!(entry_text(&path, "xl/styles.xml"), None, "{name}");
        let styles = entry_text(&path, "xl/styles2.xml").unwrap();
        assert!(styles.contains("<b/>"), "{name}: {styles}");
        assert!(
            styles.contains(r#"patternType="solid""#),
            "{name}: {styles}"
        );
        // `0.00` is the built-in number format 2.
        assert!(
            styles.contains(r#"numFmtId="2" fontId="1" fillId="2""#),
            "{name}: {styles}"
        );
        let rels = entry_text(&path, "xl/_rels/workbook.xml.rels").unwrap();
        assert!(rels.contains(r#"Target="styles2.xml""#), "{name}: {rels}");
        assert!(!rels.contains(r#"Target="styles.xml""#), "{name}: {rels}");
        let (_, sheets) = entries(&path);
        let first = sheets.iter().find(|s| s.contains("sheetFormatPr")).unwrap();
        // The cells of rows 3 and 4 have the cell format the styles part
        // added after its cell format 0; the others have none.
        assert_eq!(first.matches(" s=").count(), 4, "{name}: {first}");
        assert_eq!(first.matches(r#" s="1""#).count(), 4, "{name}: {first}");
        assert!(
            first.contains(r#"<row r="3"><c r="A3" s="1""#),
            "{name}: {first}"
        );
    }
}

#[test]
fn the_styled_workbook_has_core_properties_of_both_dates_and_the_modified_one_has_a_new_modified() {
    let dir = tempfile::tempdir().unwrap();
    write_books(dir.path());
    let core = |name: &str| entry_text(&dir.path().join(name), "docProps/core.xml");
    let created =
        r#"<dcterms:created xsi:type="dcterms:W3CDTF">2026-01-01T00:00:00Z</dcterms:created>"#;
    let styled = core(STYLED).unwrap();
    assert!(styled.contains(created), "{styled}");
    assert!(
        styled.contains(">2026-11-28T12:34:56Z</dcterms:modified>"),
        "{styled}"
    );
    // `created` is not written again for a part that exists.
    let modified = core(MODIFIED).unwrap();
    assert!(modified.contains(created), "{modified}");
    assert!(
        modified.contains(">2026-12-01T00:00:00Z</dcterms:modified>"),
        "{modified}"
    );
    assert!(!modified.contains("2026-11-28"), "{modified}");
    for (name, _) in &BOOKS[..4] {
        assert_eq!(core(name), None, "{name}");
    }
}

#[test]
fn run_returns_a_blank_error_for_a_styled_workbook_that_cannot_be_written_to_its_path() {
    for (taken, printed) in [(STYLED, 4), (MODIFIED, 5)] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(taken);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("file"), b"x").unwrap();
        let mut out = Vec::new();
        let args = args(&[Path::new("blank"), dir.path()]);
        let error = run(&args, &mut out).unwrap_err();
        assert!(matches!(&error, FixturesGenError::Blank { path: found, .. } if *found == path));
        assert_eq!(String::from_utf8(out).unwrap().lines().count(), printed);
    }
}

#[test]
fn the_modified_workbook_is_not_made_from_a_file_that_is_missing_or_is_not_a_package() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("out.xlsx");
    let missing = dir.path().join("missing.xlsx");
    write_modified(&missing, &target).unwrap_err();
    let junk = dir.path().join("junk.xlsx");
    fs::write(&junk, b"not a zip").unwrap();
    write_modified(&junk, &target).unwrap_err();
    assert!(!target.exists());
}

#[test]
fn a_text_that_is_no_part_name_is_an_error_that_names_it() {
    assert_eq!(part("/xl/styles2.xml").unwrap().as_str(), "/xl/styles2.xml");
    let error = part("styles2.xml").unwrap_err();
    assert!(error.to_string().starts_with("styles2.xml: "), "{error}");
}
