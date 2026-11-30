//! The workbook `write-shared` writes, read back with `xlsx-graft-read` and
//! from its zip entries: the one sheet `Data`, the header row, the two
//! strings of each data row stored inline, the spill of the rows to a
//! scratch file, and the command lines and failures `run` returns an error
//! for. `tests/verified.rs` has the same checks of the workbook and of the command
//! lines for `write-shared-verified`, and the checks of its verification.

mod verified;

use super::{shared_rows, write_book_with};
use crate::shared::{SHARED_HEADER, row_strings};
use crate::tests::{Refuses, read_back};
use crate::{FixturesGenError, MAX_ROWS};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ZipArchive, ZipLimits};
use xlsx_graft_spool::{Spool, SpoolFactory, TempFiles};
use xlsx_graft_write::WriteLimits;

fn args(words: &[&Path]) -> Vec<OsString> {
    words
        .iter()
        .map(|word| word.as_os_str().to_owned())
        .collect()
}

/// Runs the `write-shared` command of [`crate::run`] with `words` after it.
fn run(words: &[OsString], out: &mut dyn Write) -> Result<(), FixturesGenError> {
    let mut command = vec![OsString::from("write-shared")];
    command.extend_from_slice(words);
    crate::run(&command, out)
}

/// Runs `write-shared` with `dir` and `book`, returning what it printed.
fn write_book(dir: &Path, book: &str) -> String {
    let mut out = Vec::new();
    run(&args(&[dir, Path::new(book)]), &mut out).unwrap();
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

/// A [`SpoolFactory`] that counts the spools it makes, which are the scratch
/// files the rows are moved to.
struct CountingSpools {
    created: u32,
    inner: TempFiles,
}

impl SpoolFactory for CountingSpools {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        self.created += 1;
        self.inner.create()
    }
}

#[test]
fn run_prints_the_path_of_the_workbook_into_a_directory_it_creates() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("nested").join("written");
    assert_eq!(
        write_book(&nested, "shared-3"),
        format!("{}\n", nested.join("shared-3.xlsx").display())
    );
    assert!(nested.join("shared-3.xlsx").is_file());
}

#[test]
fn the_workbook_reads_back_as_one_sheet_data_with_the_header_and_the_rows_of_shared_book() {
    let dir = tempfile::tempdir().unwrap();
    write_book(dir.path(), "shared-3");
    let path = dir.path().join("shared-3.xlsx");
    let mut expected = vec![
        "date system Compatibility1900".to_owned(),
        "sheet \"Data\"".to_owned(),
        format!(
            "Data!1: {:?} | {:?} | {:?}",
            SHARED_HEADER[0], SHARED_HEADER[1], SHARED_HEADER[2]
        ),
    ];
    for row in 1..=3_u32 {
        let [first, second] = row_strings(row);
        expected.push(format!("Data!{}: {row} | {first:?} | {second:?}", row + 1));
    }
    assert_eq!(read_back(&path), expected);
}

#[test]
fn the_strings_are_stored_inline_and_the_workbook_has_no_shared_strings_part() {
    let dir = tempfile::tempdir().unwrap();
    write_book(dir.path(), "shared-3");
    let bytes = fs::read(dir.path().join("shared-3.xlsx")).unwrap();
    let sheet = entry(&bytes, "xl/worksheets/sheet2.xml");
    assert_eq!(sheet.matches(r#"t="inlineStr""#).count(), 3 + 3 * 2);
    assert!(sheet.contains(r#"<dimension ref="A1:C4"/>"#), "{sheet}");
    assert!(sheet.contains("<sheetFormatPr"), "{sheet}");
    let mut diagnostics = Diagnostics::new();
    let archive = ZipArchive::open(Cursor::new(&bytes), &ZipLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    assert!(archive.position(b"xl/sharedStrings.xml").is_none());
}

#[test]
fn rows_are_moved_to_a_scratch_file_only_once_they_pass_spill_at_and_are_the_same_rows() {
    let mut rows = Vec::new();
    for (spill_at, spooled) in [(1, true), (u64::MAX, false)] {
        let mut spools = CountingSpools {
            created: 0,
            inner: TempFiles::new(),
        };
        let mut written = shared_rows(&mut spools, spill_at, 50).unwrap();
        let mut bytes = Vec::new();
        written.write_sheet_data(&mut bytes).unwrap();
        assert_eq!(spools.created > 0, spooled, "spill_at {spill_at}");
        rows.push(String::from_utf8(bytes).unwrap());
    }
    assert_eq!(rows[0], rows[1]);
    assert_eq!(rows[0].matches("<row ").count(), 51);
}

#[test]
fn the_rows_of_the_book_are_moved_to_a_scratch_file_only_once_they_pass_part_spill_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.xlsx");
    for (part_spill_bytes, spooled) in [(1, true), (WriteLimits::default().part_spill_bytes, false)]
    {
        let limits = WriteLimits {
            part_spill_bytes,
            ..WriteLimits::default()
        };
        let mut spools = CountingSpools {
            created: 0,
            inner: TempFiles::new(),
        };
        write_book_with(&path, 5, &limits, None, &mut spools).unwrap();
        assert_eq!(
            spools.created > 0,
            spooled,
            "part_spill_bytes {part_spill_bytes}"
        );
    }
}

#[test]
fn run_without_exactly_a_directory_and_a_book_returns_the_usage_error() {
    let mut out = Vec::new();
    for words in [
        &[][..],
        &[Path::new("a")],
        &[Path::new("a"), Path::new("shared-3"), Path::new("b")],
    ] {
        let error = run(&args(words), &mut out).unwrap_err();
        assert!(matches!(error, FixturesGenError::Usage), "{error}");
        assert_eq!(error.exit_status(), 2);
    }
    assert!(out.is_empty());
}

#[test]
fn run_returns_a_write_shared_book_error_for_a_book_that_is_not_shared_n() {
    let dir = tempfile::tempdir().unwrap();
    let too_many = format!("shared-{}", MAX_ROWS + 1);
    for book in ["rows-3", "shared-0", "shared-x", too_many.as_str()] {
        let error = run(&args(&[dir.path(), Path::new(book)]), &mut Vec::new()).unwrap_err();
        assert!(
            matches!(&error, FixturesGenError::WriteSharedBook(given) if given == book),
            "{error}"
        );
        assert_eq!(error.exit_status(), 2);
        assert_eq!(
            error.to_string(),
            format!("{book:?} is not shared-<n> with <n> from 1 to {MAX_ROWS}")
        );
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn run_returns_an_io_error_for_a_directory_that_is_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    File::create(&file).unwrap();
    let error = run(&args(&[&file, Path::new("shared-3")]), &mut Vec::new()).unwrap_err();
    assert!(matches!(&error, FixturesGenError::Io { path, .. } if *path == file));
    assert_eq!(error.exit_status(), 1);
}

#[test]
fn run_returns_a_write_shared_error_for_a_workbook_that_cannot_be_written_to_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let taken = dir.path().join("shared-3.xlsx");
    fs::create_dir(&taken).unwrap();
    fs::write(taken.join("file"), b"x").unwrap();
    let error = run(&args(&[dir.path(), Path::new("shared-3")]), &mut Vec::new()).unwrap_err();
    assert!(matches!(&error, FixturesGenError::WriteShared { path, .. } if *path == taken));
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
    let error = run(&args(&[dir.path(), Path::new("shared-3")]), &mut Refuses).unwrap_err();
    assert!(matches!(error, FixturesGenError::Output(_)));
    assert_eq!(error.exit_status(), 1);
}
