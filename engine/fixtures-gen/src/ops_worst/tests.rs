//! The worst session of ops, the file it is written to, and the program that
//! runs a session from a file.

use super::{
    COLUMNS, LINE_BYTES, columns_line, defined_name_line, empty_rows_line, escaped_cells_line,
    generate, long_strings_line, style_line, wide_rows_line, worst_session, write,
};
use crate::FixturesGenError;
use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_host::WriteLimits;
use xlsx_graft_package::{ZipArchive, ZipLimits};

fn paths(items: &[&Path]) -> Vec<OsString> {
    items
        .iter()
        .map(|path| path.as_os_str().to_owned())
        .collect()
}

/// The text of the entry `name` of the workbook at `path`.
fn entry(path: &Path, name: &str) -> String {
    let mut diagnostics = Diagnostics::new();
    let bytes = fs::read(path).unwrap();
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
fn every_line_is_within_the_most_a_line_may_take_and_the_heavy_ones_are_nearly_that_big() {
    let session = worst_session(2, 2);
    let most = usize::try_from(WriteLimits::DEFAULT_MAX_LINE_BYTES).unwrap();
    let mut heavy = 0;
    for line in session.lines() {
        assert!(line.len() <= most, "{} bytes", line.len());
        heavy += usize::from(line.len() > 800_000);
    }
    // For each of two sheets: two lines of rows with no cell, a line of rows of
    // 16,384 cells, a line of rows of 16,384 escaped strings and a line of
    // long strings; then the `style` and the
    // `setDefinedName`.
    assert_eq!(heavy, 2 * 5 + 2);
    assert!(session.starts_with("{\"op\":\"create\"}\n"));
    assert!(session.ends_with("{\"op\":\"save\"}\n"));
}

#[test]
fn the_session_ends_ok_and_the_workbook_is_written_with_its_folder_made() {
    let dir = tempfile::tempdir().unwrap();
    let ops = dir.path().join("ops.ndjson");
    fs::write(&ops, worst_session(1, 1)).unwrap();
    let target = dir.path().join("a").join("b").join("out.xlsx");
    let mut out = Vec::new();
    write(&paths(&[&ops, &target]), &mut out).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!("{}\n", target.display())
    );
    assert!(fs::metadata(&target).unwrap().len() > 0);
}

#[test]
fn the_file_of_the_session_is_written_for_the_8_sheets_a_session_gives_rows_to() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("worst");
    let mut out = Vec::new();
    generate(&paths(&[&target]), &mut out).unwrap();
    let path = target.join("ops-worst.ndjson");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!("{}\n", path.display())
    );
    let session = fs::read_to_string(&path).unwrap();
    assert_eq!(session.matches("\"op\":\"addSheet\"").count(), 8);
    assert_eq!(session, worst_session(8, 2));
}

#[test]
fn a_command_line_that_is_not_the_files_it_takes_is_a_usage_error() {
    let mut out = Vec::new();
    let dir = Path::new("d");
    for args in [paths(&[]), paths(&[dir, dir])] {
        let error = generate(&args, &mut out).unwrap_err();
        assert!(matches!(error, FixturesGenError::Usage));
    }
    for args in [paths(&[]), paths(&[dir]), paths(&[dir, dir, dir])] {
        let error = write(&args, &mut out).unwrap_err();
        assert!(matches!(error, FixturesGenError::Usage));
    }
    assert!(out.is_empty());
}

#[test]
fn a_session_that_is_not_ok_a_file_that_is_missing_and_a_folder_that_cannot_be_made_fail() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    let ops = dir.path().join("ops.ndjson");
    let target = dir.path().join("out.xlsx");
    // A session that does not start with `create` or `open`.
    fs::write(&ops, "{\"op\":\"save\"}\n").unwrap();
    let error = write(&paths(&[&ops, &target]), &mut out).unwrap_err();
    assert!(
        matches!(&error, FixturesGenError::Ops { detail, .. } if detail.contains("missing_open"))
    );
    assert_eq!(error.exit_status(), 1);
    assert!(!target.exists());
    // A file that is not there.
    let missing = dir.path().join("missing.ndjson");
    let error = write(&paths(&[&missing, &target]), &mut out).unwrap_err();
    assert!(matches!(error, FixturesGenError::Io { .. }));
    // A folder of the target that is a file.
    let target = ops.join("out.xlsx");
    let error = write(&paths(&[&ops, &target]), &mut out).unwrap_err();
    assert!(matches!(error, FixturesGenError::Io { .. }));
    // A target with no folder at all.
    let error = write(&paths(&[&ops, Path::new("")]), &mut out).unwrap_err();
    assert!(matches!(error, FixturesGenError::Ops { .. }));
    assert!(out.is_empty());
    // A folder that cannot be made for the session's file.
    let error = generate(&paths(&[&ops.join("worst")]), &mut out).unwrap_err();
    assert!(matches!(error, FixturesGenError::Io { .. }));
}

#[test]
fn each_kind_of_line_is_close_to_the_size_it_is_meant_to_be_and_not_over() {
    let near = |line: &str, least: usize| {
        assert!(line.len() <= LINE_BYTES, "{} bytes", line.len());
        assert!(line.len() >= least, "{} bytes", line.len());
    };
    // Rows with no cell fill the line to within the size of one row.
    near(&empty_rows_line("S1"), LINE_BYTES - 20);
    // Four rows of 16,384 cells, and five strings of 32,767 escaped characters.
    let wide = wide_rows_line("S1");
    near(&wide, 800_000);
    assert_eq!(wide.matches("{\"cells\"").count(), 4);
    let escaped = escaped_cells_line("S1");
    near(&escaped, 800_000);
    assert_eq!(escaped.matches("{\"cells\"").count(), 7);
    assert_eq!(escaped.matches("\\u0061").count(), 7 * COLUMNS);
    let long = long_strings_line("S1");
    near(&long, 900_000);
    assert_eq!(long.matches("\\u0061").count(), 5 * 32_767);
    near(&style_line(), LINE_BYTES - 200);
    near(&defined_name_line(), LINE_BYTES - 200);
    let columns = columns_line("S1");
    assert_eq!(columns.matches("{\"type\":\"auto\"}").count(), COLUMNS);
    assert!(columns.contains("\"rows\":[]"));
}

#[test]
fn a_protection_with_a_password_and_no_salt_is_written_with_a_salt_of_16_zero_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let ops = dir.path().join("ops.ndjson");
    let lines = concat!(
        "{\"op\":\"create\"}\n",
        "{\"op\":\"addSheet\",\"name\":\"A\"}\n",
        "{\"op\":\"protectSheet\",\"sheet\":\"A\",\"password\":\"secret\"}\n",
        "{\"op\":\"save\"}\n",
    );
    fs::write(&ops, lines).unwrap();
    let target = dir.path().join("out.xlsx");
    write(&paths(&[&ops, &target]), &mut Vec::new()).unwrap();
    let sheet = entry(&target, "xl/worksheets/sheet2.xml");
    assert!(
        sheet.contains("saltValue=\"AAAAAAAAAAAAAAAAAAAAAA==\""),
        "{sheet}"
    );
}
