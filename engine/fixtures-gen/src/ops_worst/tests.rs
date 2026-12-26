//! The worst session of ops, the files `ops-worst` writes (the session and the
//! policy it needs), and that the host runs the session under that policy.

use super::{
    COLUMNS, LINE_BYTES, columns_line, defined_name_line, empty_rows_line, escaped_cells_line,
    generate, long_strings_line, style_line, validation_lines, wide_rows_line, worst_session,
};
use crate::FixturesGenError;
use std::ffi::OsString;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use xlsx_graft_host::{Input, Policy, WriteLimits, WriteReport, WriteRequest, write_path};

fn paths(items: &[&Path]) -> Vec<OsString> {
    items
        .iter()
        .map(|path| path.as_os_str().to_owned())
        .collect()
}

/// The report of the write session `session` run by the host's `write_path`
/// under `policy`, with the workbook written into `dir`.
fn run_session(session: &str, policy: &Policy, dir: &Path) -> WriteReport {
    let mut ops = Cursor::new(session.as_bytes().to_vec());
    let mut salt = || Ok([0; 16]);
    let request = WriteRequest {
        ops: &mut ops,
        policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    write_path(request, None, &dir.join("out.xlsx"))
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
fn the_policy_ops_worst_writes_lets_the_session_end_ok_where_the_default_policy_refuses_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    generate(&paths(&[dir.path()]), &mut out).unwrap();
    let bytes = fs::read(dir.path().join("ops-worst-policy.json")).unwrap();
    let policy = Policy::read(Input::Bytes(&bytes)).unwrap();
    let session = worst_session(1, 1);
    let report = run_session(&session, &policy, dir.path());
    assert!(report.ok, "{}", report.to_json().unwrap());
    assert!(fs::metadata(dir.path().join("out.xlsx")).unwrap().len() > 0);
    let refused = run_session(&session, &Policy::default(), dir.path());
    assert!(!refused.ok);
    let json = refused.to_json().unwrap();
    assert!(json.contains("formula_too_long"), "{json}");
}

#[test]
fn the_files_of_the_session_and_its_policy_are_written_for_the_8_sheets_a_session_gives_rows_to() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("worst");
    let mut out = Vec::new();
    generate(&paths(&[&target]), &mut out).unwrap();
    let path = target.join("ops-worst.ndjson");
    let policy = target.join("ops-worst-policy.json");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!("{}\n{}\n", path.display(), policy.display())
    );
    assert_eq!(
        fs::read_to_string(&policy).unwrap(),
        "{\"maxFormulaBytes\":1048576}\n"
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
    assert!(out.is_empty());
}

#[test]
fn generate_returns_an_io_error_when_the_folder_for_the_session_and_the_policy_cannot_be_made() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    let file = dir.path().join("file");
    fs::write(&file, "").unwrap();
    let error = generate(&paths(&[&file.join("worst")]), &mut out).unwrap_err();
    assert!(matches!(error, FixturesGenError::Io { .. }));
    assert!(out.is_empty());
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
fn the_data_validations_of_a_sheet_are_large_and_each_of_the_two_lists_passes_8_kib() {
    let lines = validation_lines("S1");
    assert_eq!(lines.len(), 64);
    let (extension, plain): (Vec<&String>, Vec<&String>) =
        lines.iter().partition(|line| line.contains("'S1'!"));
    for list in [plain, extension] {
        assert_eq!(list.len(), 32);
        let bytes: usize = list.iter().map(|line| line.len()).sum();
        assert!(bytes > 4 * 65_536, "{bytes} bytes");
        for line in list {
            assert!(
                line.starts_with(r#"{"op":"dataValidation","sheet":"S1","#),
                "{line}"
            );
            assert!(line.contains(r#""prompt":"#), "{line}");
            assert!(line.contains(r#""alert":"#), "{line}");
        }
    }
    let session = worst_session(8, 2);
    assert_eq!(session.matches(r#""op":"dataValidation""#).count(), 8 * 64);
}
