//! `SheetEdit::set_cell`, `set_cell_style`, `clear_merged_values` and
//! `append_rows` on the first worksheet of every workbook of `fixtures/`, read
//! back: the result is checked by `xlsx-graft-verify` (the error diagnostics
//! it reports are the ones it reports for the workbook before the edit), and
//! `xlsx-graft-read` reads the values written in the places the edit gave
//! them, the cells of a merged range that were cleared as empty, and the rows
//! appended.
//!
//! The test is here and not in the unit tests of `xlsx-graft-write` because
//! it reads the results with the verifier and the reader, and the workbooks
//! are the real ones of `fixtures/`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test binary: a panic is how a failing case reports"
)]

use std::io::Cursor;
use std::path::{Path, PathBuf};
use xlsx_graft_cell::{CellRef, CellValue, Date, DateSystem, ErrorValue};
use xlsx_graft_diagnostics::{Diagnostics, Severity};
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_read::{Book, ReadLimits, Row, SheetKind, Value, Workbook, WorkbookPart};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_verify::{DefaultFunctions, Rules, Targets};
use xlsx_graft_write::sheet::{CellRange, SheetEdit};
use xlsx_graft_write::{PackageEdit, RowCell, RowsWriter, WriteLimits};

/// The repository's `fixtures/` folder.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// The paths of the workbooks in `fixtures/` (`.xlsx` and `.xlsm`), sorted.
fn workbooks() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("xlsx" | "xlsm")
            )
        })
        .collect();
    paths.sort();
    paths
}

/// The codes of the diagnostics of error severity `verify` pushes for
/// `bytes`, sorted.
fn errors(bytes: &[u8]) -> Vec<String> {
    let mut diagnostics = Diagnostics::new();
    xlsx_graft_verify::verify(
        Cursor::new(bytes),
        &xlsx_graft_verify::Limits::default(),
        &Rules::default(),
        &DefaultFunctions,
        &Targets::default(),
        &mut diagnostics,
    )
    .unwrap();
    let mut codes: Vec<String> = (diagnostics.records().iter())
        .filter(|record| record.diagnostic.severity() == Severity::Error)
        .map(|record| record.diagnostic.code().as_str().to_owned())
        .collect();
    codes.sort();
    codes
}

/// The date system of the workbook `bytes`, and the name of its first sheet's
/// part when that is a worksheet.
fn first_sheet(bytes: &[u8]) -> (DateSystem, Option<PartName>) {
    let mut diagnostics = Diagnostics::new();
    let mut package = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let found = Workbook::find(&package, &mut diagnostics).unwrap();
    let limits = ReadLimits::default();
    let read = WorkbookPart::read(&mut package, &found, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    let first = read.sheets().first().and_then(|sheet| sheet.part());
    let first = first.filter(|part| part.kind() == SheetKind::Worksheet);
    let name = first.and_then(|part| package.parts().get(part.index()));
    (read.date_system(), name.map(|part| part.name().clone()))
}

/// The cell of an A1 reference.
fn at(text: &str) -> CellRef {
    CellRef::parse(text).unwrap()
}

/// Writes the cells of this test in `edit`: a number, a string, a boolean, an
/// error value and a date far from the cells the workbooks have (AA2000 to
/// AE2000), a number and a format alone in the first row, in columns the
/// workbooks leave empty (CV and CW), and the format 0 over A1; a range
/// AA3000:AC3001 that is merged, with a number in its top-left cell and
/// values in two other cells, whose values are then cleared; and, two rows
/// after the last row, a number and a string in two rows appended.
fn write(edit: &mut SheetEdit, system: DateSystem) {
    let date = Date::from_iso("2024-01-01").unwrap();
    let values = [
        ("AA2000", CellValue::Number(1.5)),
        ("AB2000", CellValue::String("text")),
        ("AC2000", CellValue::Bool(true)),
        ("AD2000", CellValue::Error(ErrorValue::DivZero)),
        ("AE2000", CellValue::Date(date)),
        ("CV1", CellValue::Integer(7)),
    ];
    for (cell, value) in values {
        let style = (cell == "CV1").then_some(0);
        let _ = edit.set_cell(at(cell), &value, style, system).unwrap();
    }
    edit.set_cell_style(at("CW1"), 0).unwrap();
    edit.set_cell_style(at("A1"), 0).unwrap();
    let merged = CellRange::parse("AA3000:AC3001").unwrap();
    edit.merge(merged).unwrap();
    for (cell, value) in [
        ("AA3000", CellValue::Number(9.0)),
        ("AB3000", CellValue::String("hidden")),
        ("AC3001", CellValue::Integer(5)),
    ] {
        let _ = edit.set_cell(at(cell), &value, None, system).unwrap();
    }
    edit.clear_merged_values(merged).unwrap();
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, 1 << 20, system);
    let first = edit.last_row() + 2;
    let cells = [
        [RowCell::new(1, None, CellValue::Number(3.5))],
        [RowCell::new(1, None, CellValue::String("appended"))],
    ];
    for (row, cells) in (first..).zip(&cells) {
        writer
            .push(&xlsx_graft_write::Row::new(row, cells))
            .unwrap();
    }
    edit.append_rows(writer.finish().unwrap()).unwrap();
}

/// The workbook `original` with `write`'s cells written in its first sheet:
/// `None` when the sheet is not a worksheet, `SheetEdit` or the package edit
/// refuses it.
fn edited(original: &[u8]) -> Option<Vec<u8>> {
    let (system, name) = first_sheet(original);
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut package = Package::open(Cursor::new(original), &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let mut edit = SheetEdit::open(&mut package, &name?, &limits, &mut diagnostics).unwrap()?;
    write(&mut edit, system);
    let mut package_edit = PackageEdit::new(package);
    edit.apply(&mut package_edit).unwrap();
    (package_edit)
        .finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics)
        .unwrap()
}

/// The rows 1, 2000, 3000, 3001, 3003 and 3004 of the first sheet of the
/// workbook `bytes`, and its date system.
fn rows_read(bytes: &[u8]) -> (DateSystem, Vec<Row>) {
    let mut diagnostics = Diagnostics::new();
    let book = Book::open(
        Cursor::new(bytes),
        &Limits::default(),
        &ReadLimits::default(),
        &mut MemorySpools,
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    let mut rows = book.rows(0).unwrap();
    let (mut row, mut found) = (Row::new(), Vec::new());
    while rows.next_row(&mut row, &mut diagnostics).unwrap() {
        if matches!(row.number(), 1 | 2000 | 3000 | 3001 | 3003 | 3004) {
            found.push(row.clone());
        }
    }
    assert!(
        diagnostics.records().is_empty(),
        "{:?}",
        diagnostics.records()
    );
    (book.date_system(), found)
}

#[test]
fn the_cells_written_in_the_first_sheet_of_each_workbook_of_fixtures_verify_and_read_back() {
    let mut done = 0;
    for path in workbooks() {
        let label = path.file_name().unwrap().to_string_lossy().into_owned();
        let original = std::fs::read(&path).unwrap();
        let Some(result) = edited(&original) else {
            continue;
        };
        done += 1;
        assert_eq!(errors(&result), errors(&original), "{label}");
        let (system, rows) = rows_read(&result);
        let serial = if system == DateSystem::Base1904 {
            43830.0
        } else {
            45292.0
        };
        let first = rows.iter().find(|row| row.number() == 1).unwrap();
        let far = rows.iter().find(|row| row.number() == 2000).unwrap();
        // CV is the 100th column and AA the 27th.
        assert_eq!(first.get(99), Some(Value::Number(7.0)), "{label}");
        assert_eq!(first.get(100), Some(Value::Empty), "{label}");
        let expected = [
            Value::Number(1.5),
            Value::String("text"),
            Value::Bool(true),
            Value::Error("#DIV/0!"),
            Value::Number(serial),
        ];
        assert_eq!(far.len(), 31, "{label}");
        assert!(far.values().take(26).all(|value| value == Value::Empty));
        let written: Vec<Value<'_>> = far.values().skip(26).collect();
        assert_eq!(written, expected, "{label}");
        // The top-left cell of the merged range keeps its number, and the
        // cells of the range that had values read as empty.
        let row = |number: u32| rows.iter().find(|row| row.number() == number).unwrap();
        assert_eq!(row(3000).get(26), Some(Value::Number(9.0)), "{label}");
        assert_eq!(row(3000).get(27), Some(Value::Empty), "{label}");
        assert_eq!(row(3001).get(28), Some(Value::Empty), "{label}");
        // The rows appended, two rows after the last row written (3001).
        assert_eq!(row(3003).get(0), Some(Value::Number(3.5)), "{label}");
        assert_eq!(row(3004).get(0), Some(Value::String("appended")), "{label}");
    }
    assert!(done >= 10, "{done}");
}

/// The text of the part `name` of the workbook `bytes`.
fn part_text(bytes: &[u8], name: &str) -> String {
    let mut diagnostics = Diagnostics::new();
    let mut package = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let index = (package.parts().iter())
        .position(|part| part.name().as_str() == name)
        .unwrap();
    let limit = xlsx_graft_diagnostics::Limit::default_of(1 << 24);
    let text = package
        .read_xml_part(index, limit, &mut diagnostics)
        .unwrap()
        .unwrap();
    String::from_utf8(text).unwrap()
}

#[test]
fn pivot_refresh_xlsx_verifies_has_the_new_numbers_and_marks_the_pivot_cache() {
    let original = std::fs::read(folder().join("pivot.xlsx")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    std::fs::write(from.join("pivot.xlsx"), &original).unwrap();
    let to = dir.path().join("to");
    let args: Vec<std::ffi::OsString> = vec!["cells-edit".into(), from.into(), (&to).into()];
    let mut out = Vec::new();
    xlsx_graft_fixtures_gen::run(&args, &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    let path = to.join("pivot-refresh.xlsx");
    assert!(
        out.ends_with(&format!("{}\n", path.display())),
        "no note is printed after the path: {out}"
    );
    let result = std::fs::read(&path).unwrap();
    assert_eq!(errors(&result), errors(&original));
    // The pivot cache is marked, and nothing else of the definition changed.
    let before = part_text(&original, "/xl/pivotCache/pivotCacheDefinition1.xml");
    let after = part_text(&result, "/xl/pivotCache/pivotCacheDefinition1.xml");
    assert!(!before.contains("refreshOnLoad"), "{before}");
    assert!(after.contains(r#" refreshOnLoad="1""#), "{after}");
    assert_eq!(after.replacen(r#" refreshOnLoad="1""#, "", 1), before);
    // The body of the table `Data` holds, in its second column, has the new
    // numbers, and `AA2000` has a number.
    let mut diagnostics = Diagnostics::new();
    let book = Book::open(
        Cursor::new(&result[..]),
        &Limits::default(),
        &ReadLimits::default(),
        &mut MemorySpools,
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    let mut rows = book.rows(1).unwrap();
    let mut row = Row::new();
    let (mut quantities, mut far) = (Vec::new(), None);
    let number = |value: Option<Value<'_>>| match value {
        Some(Value::Number(number)) => Some(number),
        _ => None,
    };
    while rows.next_row(&mut row, &mut diagnostics).unwrap() {
        if (2..=5).contains(&row.number()) {
            quantities.push(number(row.get(1)));
        }
        if row.number() == 2000 {
            // AA is the 27th column.
            far = number(row.get(26));
        }
    }
    assert_eq!(quantities, [200.0, 300.0, 500.0, 100.0].map(Some));
    assert_eq!(far, Some(2000.0));
}
