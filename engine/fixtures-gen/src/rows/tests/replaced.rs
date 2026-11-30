//! `rows-replaced.xlsx`: `chart.xlsx` with the rows of its first sheet
//! replaced, verified with `xlsx-graft-verify` (the same error codes as
//! `chart.xlsx`) and read back with `xlsx-graft-read` and from its zip
//! entries, and the failures `run` returns
//! an error for when `chart.xlsx` cannot be used.

use super::{args, entry, fixtures, write_book};
use crate::{FixturesGenError, run};
use std::collections::BTreeSet;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use xlsx_graft_diagnostics::{Diagnostics, Severity};
use xlsx_graft_package::Limits as PackageLimits;
use xlsx_graft_read::{Book, ReadLimits, Row, Value};
use xlsx_graft_spool::TempFiles;
use xlsx_graft_verify::{DefaultFunctions, Rules, Targets};

/// The codes of the errors `xlsx-graft-verify` finds in `bytes`.
fn error_codes(bytes: &[u8]) -> BTreeSet<String> {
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
    (diagnostics.records().iter())
        .filter(|record| record.diagnostic.severity() == Severity::Error)
        .map(|record| record.diagnostic.code().as_str().to_owned())
        .collect()
}

/// The workbook `rows` wrote as `rows-replaced.xlsx`.
fn replaced() -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    write_book(dir.path());
    fs::read(dir.path().join("rows-replaced.xlsx")).unwrap()
}

#[test]
fn the_workbook_has_the_error_codes_chart_xlsx_has_and_reads_with_the_rows_of_the_sheet() {
    let bytes = replaced();
    let original = fs::read(fixtures().join("chart.xlsx")).unwrap();
    assert_eq!(error_codes(&bytes), error_codes(&original));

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
    let names: Vec<&str> = book.sheets().iter().map(|s| s.name()).collect();
    assert_eq!(names, ["Sheet1"]);
    let mut rows = book.rows(0).unwrap();
    let mut row = Row::new();
    let mut numbers = Vec::new();
    let mut labels = Vec::new();
    while rows.next_row(&mut row, &mut diagnostics).unwrap() {
        numbers.push(row.number());
        if [1, 2, 5_000].contains(&row.number()) {
            labels.push(format!("{:?}", row.get(0)));
        }
    }
    // The cells of the part before the replacement (the header strings and
    // the numbers of rows 1 to 4) are gone.
    let expected = [1, 2, 5_000].map(|n| format!("{:?}", Some(Value::String(&format!("row {n}")))));
    assert_eq!(labels, expected);
    assert_eq!(numbers.iter().filter(|n| **n <= 5_000).count(), 5_000);
    assert!(diagnostics.records().is_empty());
}

#[test]
fn the_sheet_has_the_dimension_of_the_cells_the_heights_the_layout_and_the_drawing_of_the_part() {
    let bytes = replaced();
    let sheet = entry(&bytes, "xl/worksheets/sheet1.xml");
    for needle in [
        r#"<dimension ref="A1:N5000"/>"#,
        r#"<row r="500" ht="30" customHeight="1">"#,
        r#"<row r="5000" ht="30" customHeight="1">"#,
        r#"<row r="5002" ht="40" customHeight="1"/></sheetData>"#,
        r#"<cols><col min="1" max="4" width="18" customWidth="1"/></cols>"#,
        "<pane ",
        r#"</sheetData><phoneticPr fontId="1"/><pageMargins"#,
        r#"<drawing r:id="rId1"/></worksheet>"#,
    ] {
        assert!(sheet.contains(needle), "{needle}");
    }
    // The rows of the part (with their `spans`) are gone, and a row without a
    // height has none.
    assert!(!sheet.contains("spans=") && sheet.contains(r#"<row r="499">"#));
    // The cell formats are added to the styles part.
    let styles = entry(&bytes, "xl/styles.xml");
    for code in ["yyyy-mm-dd", "hh:mm:ss", "yyyy-mm-dd hh:mm:ss", "[h]:mm:ss"] {
        assert!(styles.contains(code), "{code}");
    }
}

#[test]
fn run_returns_a_rows_error_for_a_chart_xlsx_that_is_missing_or_not_a_package() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    let to = dir.path().join("to");
    fs::create_dir(&from).unwrap();
    let words = args(&[Path::new("rows"), &from, &to]);
    let target = to.join("rows-replaced.xlsx");
    for content in [None, Some(&b"not a zip"[..])] {
        if let Some(content) = content {
            fs::write(from.join("chart.xlsx"), content).unwrap();
        }
        let mut out = Vec::new();
        let error = run(&words, &mut out).unwrap_err();
        assert!(
            matches!(&error, FixturesGenError::Rows { path, .. } if *path == target),
            "{error}"
        );
        assert_eq!(error.exit_status(), 1);
        // `rows-added.xlsx` was written and printed before.
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("{}\n", to.join("rows-added.xlsx").display())
        );
        assert!(!target.exists());
    }
}

#[test]
fn run_returns_a_rows_error_for_a_rows_replaced_xlsx_that_cannot_be_written_to_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let taken = dir.path().join("rows-replaced.xlsx");
    fs::create_dir(&taken).unwrap();
    fs::write(taken.join("file"), b"x").unwrap();
    let words = args(&[Path::new("rows"), &fixtures(), dir.path()]);
    let error = run(&words, &mut Vec::new()).unwrap_err();
    assert!(matches!(&error, FixturesGenError::Rows { path, .. } if *path == taken));
    assert!(dir.path().join("rows-added.xlsx").is_file());
}
