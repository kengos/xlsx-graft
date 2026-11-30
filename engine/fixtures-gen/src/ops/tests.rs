//! The workbooks `ops` writes, read back: the entries of each, the dates and
//! the font the sessions give, and the command lines and failures `run`
//! returns an error for.

use crate::tests::Refuses;
use crate::{FixturesGenError, run};
use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ZipArchive, ZipLimits};

/// The repository's `fixtures/` folder.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn args(words: &[&Path]) -> Vec<OsString> {
    words
        .iter()
        .map(|word| word.as_os_str().to_owned())
        .collect()
}

/// Runs `ops` over `from` into `to`, returning what it printed.
fn ops(from: &Path, to: &Path) -> Result<String, FixturesGenError> {
    let mut out = Vec::new();
    run(&args(&[Path::new("ops"), from, to]), &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

/// The text of the entry `name` of the workbook at `path`, when it has one.
fn entry(path: &Path, name: &str) -> Option<String> {
    let mut diagnostics = Diagnostics::new();
    let bytes = fs::read(path).unwrap();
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
fn run_writes_the_created_workbooks_and_two_sessions_of_each_fixture_and_prints_each_path() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("made").join("ops");
    let printed = ops(&fixtures(), &to).unwrap();
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines[0], to.join("ops-create.xlsx").to_str().unwrap());
    assert_eq!(lines[1], to.join("ops-create-font.xlsx").to_str().unwrap());
    let sources: Vec<String> = fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("xlsx" | "xlsm")
            )
        })
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(lines[2], to.join("ops-sheets.xlsx").to_str().unwrap());
    assert_eq!(lines.len(), 3 + 2 * sources.len());
    for line in &lines {
        assert!(Path::new(line).is_file(), "{line}");
    }
    assert!(to.join("table-opened.xlsx").is_file());
    assert!(to.join("macro-opened.xlsm").is_file());
    assert!(to.join("table-sheets.xlsx").is_file());
    assert!(to.join("macro-sheets.xlsm").is_file());
}

#[test]
fn the_sheets_workbook_has_the_sheets_the_ops_arrange_and_the_dates_they_give() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("ops-sheets.xlsx");
    let workbook = entry(&path, "xl/workbook.xml").unwrap();
    let names: Vec<&str> = workbook
        .split("<sheet ")
        .skip(1)
        .map(|sheet| sheet.split('"').nth(1).unwrap())
        .collect();
    assert_eq!(names, ["Hidden", "Summary", "Values"]);
    assert!(workbook.contains(r#"state="hidden""#), "{workbook}");
    assert!(workbook.contains("Values!$A$1"), "{workbook}");
    assert!(!workbook.contains("Local"), "{workbook}");
    let core = entry(&path, "docProps/core.xml").unwrap();
    assert!(core.contains("2026-01-01T00:00:00Z"), "{core}");
}

#[test]
fn an_opened_workbook_gets_a_first_sheet_a_defined_name_and_the_active_tab_on_it() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("table-sheets.xlsx");
    let workbook = entry(&path, "xl/workbook.xml").unwrap();
    let first = workbook.split("<sheet ").nth(1).unwrap();
    assert!(first.starts_with(r#"name="Added""#), "{workbook}");
    assert!(workbook.contains("AddedCell"), "{workbook}");
    assert!(workbook.contains("Added!$A$1"), "{workbook}");
    let core = entry(&path, "docProps/core.xml").unwrap();
    assert!(core.contains("2026-11-30T12:00:00Z"), "{core}");
}

#[test]
fn the_created_workbooks_have_the_dates_and_the_font_their_sessions_give() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    for name in ["ops-create.xlsx", "ops-create-font.xlsx"] {
        let core = entry(&dir.path().join(name), "docProps/core.xml").unwrap();
        assert!(core.contains("2026-01-01T00:00:00Z"), "{name}: {core}");
        assert!(core.contains("2026-11-30T12:00:00Z"), "{name}: {core}");
    }
    let plain = entry(&dir.path().join("ops-create.xlsx"), "xl/styles.xml").unwrap();
    assert!(!plain.contains("Yu Gothic"));
    let font = entry(&dir.path().join("ops-create-font.xlsx"), "xl/styles.xml").unwrap();
    assert!(font.contains("Yu Gothic"));
    let sheet = entry(
        &dir.path().join("ops-create-font.xlsx"),
        "xl/worksheets/sheet2.xml",
    )
    .unwrap();
    assert!(sheet.contains(r#"defaultRowHeight="20""#), "{sheet}");
}

#[test]
fn an_opened_workbook_has_its_modified_date_written_anew() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let core = entry(&dir.path().join("table-opened.xlsx"), "docProps/core.xml").unwrap();
    assert!(core.contains("2026-11-30T12:00:00Z"), "{core}");
}

#[test]
fn run_refuses_a_command_line_that_is_not_two_directories() {
    for words in [
        &["ops"][..],
        &["ops", "one"][..],
        &["ops", "a", "b", "c"][..],
    ] {
        let words: Vec<OsString> = words.iter().map(OsString::from).collect();
        let err = run(&words, &mut Vec::new()).unwrap_err();
        assert!(matches!(err, FixturesGenError::Usage));
        assert_eq!(err.exit_status(), 2);
    }
}

#[test]
fn run_returns_an_io_error_when_the_target_folder_is_a_file_or_the_source_is_not_there() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    fs::write(&file, b"x").unwrap();
    let err = ops(&fixtures(), &file.join("inside")).unwrap_err();
    assert!(matches!(err, FixturesGenError::Io { .. }), "{err}");
    let err = ops(&dir.path().join("none"), dir.path()).unwrap_err();
    assert!(matches!(err, FixturesGenError::Io { .. }), "{err}");
    assert_eq!(err.exit_status(), 1);
}

#[test]
fn a_workbook_that_is_no_zip_is_an_error_whose_message_holds_the_report_json() {
    let from = tempfile::tempdir().unwrap();
    fs::write(from.path().join("broken.xlsx"), b"not a zip").unwrap();
    let to = tempfile::tempdir().unwrap();
    let err = ops(from.path(), to.path()).unwrap_err();
    let target = to.path().join("broken-opened.xlsx");
    assert!(
        matches!(&err, FixturesGenError::Ops { path, detail } if path == &target && detail.starts_with(r#"{"ok":false"#)),
        "{err}"
    );
    assert_eq!(err.exit_status(), 1);
    assert!(!target.exists());
}

#[test]
fn run_returns_an_output_error_when_writing_a_path_to_the_output_fails() {
    let dir = tempfile::tempdir().unwrap();
    let err = run(
        &args(&[Path::new("ops"), &fixtures(), dir.path()]),
        &mut Refuses,
    )
    .unwrap_err();
    assert!(matches!(err, FixturesGenError::Output(_)));
    assert!(dir.path().join("ops-create.xlsx").exists());
}
