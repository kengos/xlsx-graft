//! The workbook `rows` writes, verified with `xlsx-graft-verify` and read
//! back with `xlsx-graft-read` and from its zip entries: the sheets, the row
//! count, values of several kinds, the `dimension` of each sheet, the
//! layout elements of the first sheet (`pane`, `cols`, `mergeCell`,
//! `sheetProtection`), the number formats of the styles part, and the
//! command lines and failures `run` returns an error for; `replaced` covers
//! `rows-replaced.xlsx`.

mod replaced;

use super::data::{Formats, rows};
use crate::tests::Refuses;
use crate::{FixturesGenError, run};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use xlsx_graft_diagnostics::{Diagnostics, Severity};
use xlsx_graft_package::{Limits as PackageLimits, ZipArchive, ZipLimits};
use xlsx_graft_read::{Book, ReadLimits, Row, Value};
use xlsx_graft_spool::{Spool, SpoolFactory, TempFiles};
use xlsx_graft_style::{StyleLimits, StylesEdit};
use xlsx_graft_verify::{DefaultFunctions, Rules, Targets};
use xlsx_graft_write::blank::{self, Defaults};

fn args(words: &[&Path]) -> Vec<OsString> {
    words
        .iter()
        .map(|word| word.as_os_str().to_owned())
        .collect()
}

/// The repository's `fixtures/` folder.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Runs `rows` on `fixtures/` into `dir`, returning what it printed.
fn write_book(dir: &Path) -> String {
    let mut out = Vec::new();
    run(&args(&[Path::new("rows"), &fixtures(), dir]), &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The text of the entry `name` of the workbook `bytes`.
fn entry(bytes: &[u8], name: &str) -> String {
    let mut diagnostics = Diagnostics::new();
    let mut archive = ZipArchive::open(Cursor::new(bytes), &ZipLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let index = archive.position(name.as_bytes()).unwrap();
    let mut entry = archive
        .open_entry(index, &mut diagnostics)
        .unwrap()
        .unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    text
}

#[test]
fn run_prints_the_path_of_each_workbook_into_a_directory_it_creates() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("nested").join("rows");
    assert_eq!(
        write_book(&nested),
        format!(
            "{}\n{}\n",
            nested.join("rows-added.xlsx").display(),
            nested.join("rows-replaced.xlsx").display()
        )
    );
}

#[test]
fn the_workbook_verifies_with_no_error_and_reads_with_5000_rows_in_two_sheets() {
    let dir = tempfile::tempdir().unwrap();
    write_book(dir.path());
    let bytes = fs::read(dir.path().join("rows-added.xlsx")).unwrap();
    let mut diagnostics = Diagnostics::new();
    xlsx_graft_verify::verify(
        Cursor::new(&bytes),
        &xlsx_graft_verify::Limits::default(),
        &Rules::default(),
        &DefaultFunctions,
        &Targets::default(),
        &mut diagnostics,
    )
    .unwrap();
    let errors: Vec<_> = (diagnostics.records().iter())
        .filter(|record| record.diagnostic.severity() == Severity::Error)
        .map(|record| record.diagnostic.code().as_str().to_owned())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");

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
    assert_eq!(names, ["Rows", "Empty"]);
    let mut rows = book.rows(0).unwrap();
    let mut row = Row::new();
    let mut count = 0;
    let mut seen = Vec::new();
    while rows.next_row(&mut row, &mut diagnostics).unwrap() {
        count += 1;
        if [1, 2, 1_000, 5_000].contains(&row.number()) {
            seen.push((
                row.number(),
                row.values().map(|v| format!("{v:?}")).collect::<Vec<_>>(),
            ));
        }
    }
    assert_eq!(count, 5_000);
    let columns = |number: u32| &seen.iter().find(|(n, _)| *n == number).unwrap().1;
    assert_eq!(columns(1)[0], format!("{:?}", Value::String("row 1")));
    assert_eq!(columns(1)[3], format!("{:?}", Value::Number(1_000.0)));
    assert_eq!(columns(2)[7], format!("{:?}", Value::Bool(true)));
    assert_eq!(
        columns(5_000)[0],
        format!("{:?}", Value::String("row 5000"))
    );
    // Row 1,000's column C is cut at 32,767 UTF-16 code units: the 32,766 `x`
    // and no half of the pair that follows them.
    let cut = "x".repeat(32_766);
    assert_eq!(columns(1_000)[2], format!("{:?}", Value::String(&cut)));
    // Column M, the elapsed time of row `n`, is `n * 0.25` days: 6 hours for
    // row 1, 12 hours for row 2 and 250 days for row 1,000.
    let hours: [(u32, u64); 3] = [(1, 6), (2, 12), (1_000, 250 * 24)];
    for (number, hours) in hours {
        let milliseconds = hours * 3_600_000;
        let expected = format!("Elapsed(Elapsed {{ milliseconds: {milliseconds} }})");
        assert_eq!(columns(number)[12], expected);
    }
    assert!(diagnostics.records().is_empty());
}

#[test]
fn each_sheet_has_its_dimension_and_the_first_its_layout_and_the_styles_part_its_formats() {
    let dir = tempfile::tempdir().unwrap();
    write_book(dir.path());
    let bytes = fs::read(dir.path().join("rows-added.xlsx")).unwrap();
    let rows = entry(&bytes, "xl/worksheets/sheet2.xml");
    assert!(
        rows.contains(r#"<dimension ref="A1:N5000"/>"#),
        "{}",
        &rows[..600]
    );
    assert!(rows.contains(r#"<mergeCell ref="AA1:AB2"/>"#));
    assert!(rows.contains("<sheetProtection") && !rows.contains("password"));
    assert!(rows.contains("<pane") && rows.contains("<cols>"));
    let empty = entry(&bytes, "xl/worksheets/sheet3.xml");
    assert!(
        empty.ends_with(
            r#"<dimension ref="A1"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData/></worksheet>"#
        ),
        "{empty}"
    );
    let styles = entry(&bytes, "xl/styles.xml");
    for code in ["yyyy-mm-dd", "hh:mm:ss", "yyyy-mm-dd hh:mm:ss", "[h]:mm:ss"] {
        assert!(styles.contains(code), "{code}: {styles}");
    }
}

#[test]
fn rows_added_has_the_height_of_every_500th_row_and_no_row_after_row_5000() {
    let dir = tempfile::tempdir().unwrap();
    write_book(dir.path());
    let bytes = fs::read(dir.path().join("rows-added.xlsx")).unwrap();
    let sheet = entry(&bytes, "xl/worksheets/sheet2.xml");
    assert!(sheet.contains(r#"<row r="500" ht="30" customHeight="1">"#));
    assert!(sheet.contains(r#"<row r="1000" ht="30" customHeight="1">"#));
    assert!(sheet.contains(r#"<row r="499">"#) && !sheet.contains(r#"r="5002""#));
}

#[test]
fn run_without_exactly_two_directories_returns_the_usage_error() {
    let mut out = Vec::new();
    for words in [
        &[Path::new("rows")][..],
        &[Path::new("rows"), Path::new("a")],
        &[
            Path::new("rows"),
            Path::new("a"),
            Path::new("b"),
            Path::new("c"),
        ],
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
    let words = args(&[Path::new("rows"), &fixtures(), &file]);
    let error = run(&words, &mut Vec::new()).unwrap_err();
    assert!(matches!(&error, FixturesGenError::Io { path, .. } if *path == file));
    assert_eq!(error.exit_status(), 1);
}

#[test]
fn run_returns_a_rows_error_for_a_workbook_that_cannot_be_written_to_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let taken = dir.path().join("rows-added.xlsx");
    fs::create_dir(&taken).unwrap();
    fs::write(taken.join("file"), b"x").unwrap();
    let words = args(&[Path::new("rows"), &fixtures(), dir.path()]);
    let error = run(&words, &mut Vec::new()).unwrap_err();
    assert!(matches!(&error, FixturesGenError::Rows { path, .. } if *path == taken));
    assert_eq!(error.exit_status(), 1);
    assert!(
        error
            .to_string()
            .starts_with(&format!("{}: ", taken.display()))
    );
}

#[test]
fn run_returns_an_output_error_when_writing_the_path_to_the_output_fails() {
    let dir = tempfile::tempdir().unwrap();
    let words = args(&[Path::new("rows"), &fixtures(), dir.path()]);
    let error = run(&words, &mut Refuses).unwrap_err();
    assert!(matches!(error, FixturesGenError::Output(_)));
    assert_eq!(error.exit_status(), 1);
    // The output of the second path fails too, after the first is printed.
    let mut out = RefusesAfter { lines: 1, seen: 0 };
    let error = run(&words, &mut out).unwrap_err();
    assert!(matches!(error, FixturesGenError::Output(_)));
    assert!(dir.path().join("rows-replaced.xlsx").exists());
}

/// An output that accepts `lines` lines (up to the `lines`th line feed, the
/// bytes of the line included) and refuses every write after them.
struct RefusesAfter {
    lines: usize,
    seen: usize,
}

impl std::io::Write for RefusesAfter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.seen >= self.lines {
            return Err(io::Error::other("closed"));
        }
        self.seen += buf.iter().filter(|byte| **byte == b'\n').count();
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A `SpoolFactory` that counts the spools it makes.
struct CountingSpools {
    inner: TempFiles,
    created: usize,
}

impl SpoolFactory for CountingSpools {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        self.created += 1;
        self.inner.create()
    }
}

#[test]
fn the_rows_of_the_sheet_pass_64_kib_and_reach_a_scratch_file() {
    let mut styles = StylesEdit::read(
        blank::styles(Defaults::default().font()).as_bytes(),
        &StyleLimits::default(),
    )
    .unwrap();
    let formats = Formats::add(&mut styles).unwrap();
    let mut spools = CountingSpools {
        inner: TempFiles::new(),
        created: 0,
    };
    rows(&mut spools, &formats, false).unwrap();
    assert!(spools.created >= 1, "{}", spools.created);
}
