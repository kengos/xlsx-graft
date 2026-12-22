//! The write session and the edit session `shared-ops` writes, as text, as
//! files, and run by the host's `write_path` over the workbook they write and
//! the workbook they edit.

use super::{edit_session, max_line, run, write_session};
use crate::tests::{Refuses, read_back};
use crate::{FixturesGenError, write_shared_book};
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use xlsx_graft_host::{Policy, WriteLimits, WriteRequest, write_path};

fn args(words: &[&Path]) -> Vec<OsString> {
    words
        .iter()
        .map(|word| word.as_os_str().to_owned())
        .collect()
}

/// The text `write_session` writes for `rows` and `max_line`.
fn session(rows: u32, max_line: usize) -> String {
    let mut bytes = Vec::new();
    write_session(&mut bytes, rows, max_line).unwrap();
    String::from_utf8(bytes).unwrap()
}

/// Runs `shared-ops` for the words, `dir` and `book`, giving what it printed.
fn run_book(dir: &Path, book: &str) -> Result<String, FixturesGenError> {
    let mut out = Vec::new();
    run(&args(&[dir, Path::new(book)]), &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

/// Runs the session in the file `ops` with `write_path` over `input` (none
/// when the session creates the workbook) and writes the workbook to
/// `output`; the session's report `ok`.
fn run_session(ops: &Path, input: Option<&Path>, output: &Path) -> bool {
    let mut reader = std::io::BufReader::new(fs::File::open(ops).unwrap());
    let mut salt = || Ok([0; 16]);
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    write_path(request, input, output).ok
}

#[test]
fn the_write_session_of_2_rows_is_the_whole_file() {
    assert_eq!(
        session(2, 1 << 20),
        concat!(
            "{\"op\":\"create\"}\n",
            "{\"op\":\"addSheet\",\"name\":\"Data\"}\n",
            "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
            "{\"cells\":[\"number\",\"first\",\"second\"]},",
            "{\"cells\":[1,\"row 0000001: the first of two strings in the row\",\"row 0000001: the second of two strings in the row\"]},",
            "{\"cells\":[2,\"row 0000002: the first of two strings in the row\",\"row 0000002: the second of two strings in the row\"]}",
            "]}\n",
            "{\"op\":\"save\"}\n",
        )
    );
}

#[test]
fn a_rows_line_is_split_before_the_row_that_would_pass_the_longest_line() {
    // The first `rows` line with the header row and rows 1 and 2 is 309 bytes
    // without its newline; a third row would make it 426.
    let split_after_row_2 = concat!(
        "{\"op\":\"create\"}\n",
        "{\"op\":\"addSheet\",\"name\":\"Data\"}\n",
        "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
        "{\"cells\":[\"number\",\"first\",\"second\"]},",
        "{\"cells\":[1,\"row 0000001: the first of two strings in the row\",\"row 0000001: the second of two strings in the row\"]},",
        "{\"cells\":[2,\"row 0000002: the first of two strings in the row\",\"row 0000002: the second of two strings in the row\"]}",
        "]}\n",
        "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
        "{\"cells\":[3,\"row 0000003: the first of two strings in the row\",\"row 0000003: the second of two strings in the row\"]}",
        "]}\n",
        "{\"op\":\"save\"}\n",
    );
    // A line of exactly the longest line is kept whole.
    assert_eq!(session(3, 309), split_after_row_2);
    assert_eq!(session(3, 400), split_after_row_2);
    // With one byte less, row 2 starts the second line.
    assert_eq!(
        session(3, 308),
        concat!(
            "{\"op\":\"create\"}\n",
            "{\"op\":\"addSheet\",\"name\":\"Data\"}\n",
            "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
            "{\"cells\":[\"number\",\"first\",\"second\"]},",
            "{\"cells\":[1,\"row 0000001: the first of two strings in the row\",\"row 0000001: the second of two strings in the row\"]}",
            "]}\n",
            "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
            "{\"cells\":[2,\"row 0000002: the first of two strings in the row\",\"row 0000002: the second of two strings in the row\"]},",
            "{\"cells\":[3,\"row 0000003: the first of two strings in the row\",\"row 0000003: the second of two strings in the row\"]}",
            "]}\n",
            "{\"op\":\"save\"}\n",
        )
    );
}

#[test]
fn a_row_longer_than_the_longest_line_is_alone_in_its_line_and_no_line_is_empty() {
    // The header row alone makes a `rows` line of 75 bytes and a data row alone
    // one of 154.
    let alone = concat!(
        "{\"op\":\"create\"}\n",
        "{\"op\":\"addSheet\",\"name\":\"Data\"}\n",
        "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
        "{\"cells\":[\"number\",\"first\",\"second\"]}",
        "]}\n",
        "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
        "{\"cells\":[1,\"row 0000001: the first of two strings in the row\",\"row 0000001: the second of two strings in the row\"]}",
        "]}\n",
        "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
        "{\"cells\":[2,\"row 0000002: the first of two strings in the row\",\"row 0000002: the second of two strings in the row\"]}",
        "]}\n",
        "{\"op\":\"save\"}\n",
    );
    // 100 is more than the header row's line and less than a data row's; 50 and
    // 0 are less than the header row's too.
    for max_line in [100, 50, 0] {
        assert_eq!(session(2, max_line), alone);
    }
}

#[test]
fn the_longest_line_is_one_byte_less_than_the_most_the_host_reads() {
    assert_eq!(max_line(), 1_048_575);
}

#[test]
fn the_edit_session_writes_minus_1_in_column_a_of_the_sheets_row_n_over_2_plus_1() {
    assert_eq!(
        edit_session(4),
        concat!(
            "{\"op\":\"open\"}\n",
            "{\"op\":\"cell\",\"sheet\":\"Data\",\"at\":\"A3\",\"number\":-1}\n",
            "{\"op\":\"save\"}\n",
        )
    );
    // 5 / 2 is 2 in integer division, so the sheet's row 3 again.
    assert_eq!(
        edit_session(5),
        concat!(
            "{\"op\":\"open\"}\n",
            "{\"op\":\"cell\",\"sheet\":\"Data\",\"at\":\"A3\",\"number\":-1}\n",
            "{\"op\":\"save\"}\n",
        )
    );
    assert_eq!(
        edit_session(100_000),
        concat!(
            "{\"op\":\"open\"}\n",
            "{\"op\":\"cell\",\"sheet\":\"Data\",\"at\":\"A50001\",\"number\":-1}\n",
            "{\"op\":\"save\"}\n",
        )
    );
}

#[test]
fn run_writes_the_directory_and_both_files_and_prints_their_paths() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("a").join("b");
    let printed = run_book(&target, "shared-4").unwrap();
    let write = target.join("shared-4.ndjson");
    let edit = target.join("shared-4-edit.ndjson");
    assert_eq!(
        printed,
        format!("{}\n{}\n", write.display(), edit.display())
    );
    assert_eq!(
        fs::read_to_string(&write).unwrap(),
        concat!(
            "{\"op\":\"create\"}\n",
            "{\"op\":\"addSheet\",\"name\":\"Data\"}\n",
            "{\"op\":\"rows\",\"sheet\":\"Data\",\"rows\":[",
            "{\"cells\":[\"number\",\"first\",\"second\"]},",
            "{\"cells\":[1,\"row 0000001: the first of two strings in the row\",\"row 0000001: the second of two strings in the row\"]},",
            "{\"cells\":[2,\"row 0000002: the first of two strings in the row\",\"row 0000002: the second of two strings in the row\"]},",
            "{\"cells\":[3,\"row 0000003: the first of two strings in the row\",\"row 0000003: the second of two strings in the row\"]},",
            "{\"cells\":[4,\"row 0000004: the first of two strings in the row\",\"row 0000004: the second of two strings in the row\"]}",
            "]}\n",
            "{\"op\":\"save\"}\n",
        )
    );
    assert_eq!(
        fs::read_to_string(&edit).unwrap(),
        concat!(
            "{\"op\":\"open\"}\n",
            "{\"op\":\"cell\",\"sheet\":\"Data\",\"at\":\"A3\",\"number\":-1}\n",
            "{\"op\":\"save\"}\n",
        )
    );
    assert!(!target.join("shared-4.ndjson.part").exists());
    assert!(!target.join("shared-4-edit.ndjson.part").exists());
}

#[test]
fn a_book_that_is_not_shared_n_is_an_error_with_exit_status_2() {
    let dir = tempfile::tempdir().unwrap();
    for book in ["rows-10", "shared-0", "shared-1048576", "shared", "10"] {
        let error = run_book(dir.path(), book).unwrap_err();
        assert!(matches!(&error, FixturesGenError::SharedOpsBook(given) if given == book));
        assert_eq!(error.exit_status(), 2);
    }
    assert_eq!(
        run_book(dir.path(), "rows-10").unwrap_err().to_string(),
        "\"rows-10\" is not shared-<n> with <n> from 1 to 1048575"
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn a_command_line_that_is_not_a_directory_and_a_book_is_a_usage_error() {
    let dir = Path::new("d");
    let mut out = Vec::new();
    for words in [vec![], vec![dir], vec![dir, dir, dir]] {
        let error = run(&args(&words), &mut out).unwrap_err();
        assert!(matches!(error, FixturesGenError::Usage));
        assert_eq!(error.exit_status(), 2);
    }
    assert!(out.is_empty());
}

#[test]
fn files_that_cannot_be_written_and_an_output_that_refuses_are_errors_with_exit_status_1() {
    let dir = tempfile::tempdir().unwrap();
    // A directory that is a file.
    let file = dir.path().join("file");
    fs::write(&file, "").unwrap();
    let error = run_book(&file, "shared-4").unwrap_err();
    assert!(matches!(error, FixturesGenError::Io { .. }));
    assert_eq!(error.exit_status(), 1);
    // A temporary file that is a directory cannot be created.
    let part = dir.path().join("part");
    fs::create_dir_all(part.join("shared-4.ndjson.part")).unwrap();
    let error = run_book(&part, "shared-4").unwrap_err();
    assert!(matches!(error, FixturesGenError::Io { .. }));
    // A file name that is a directory cannot be replaced.
    let named = dir.path().join("named");
    fs::create_dir_all(named.join("shared-4.ndjson")).unwrap();
    let error = run_book(&named, "shared-4").unwrap_err();
    assert!(matches!(error, FixturesGenError::Io { .. }));
    // The edit file's name, likewise, after the write file was written.
    let edit = dir.path().join("edit");
    fs::create_dir_all(edit.join("shared-4-edit.ndjson")).unwrap();
    let error = run_book(&edit, "shared-4").unwrap_err();
    assert!(matches!(error, FixturesGenError::Io { .. }));
    assert!(edit.join("shared-4.ndjson").is_file());
    // An output that refuses the path.
    let error = run(&args(&[dir.path(), Path::new("shared-4")]), &mut Refuses).unwrap_err();
    assert!(matches!(error, FixturesGenError::Output(_)));
    assert_eq!(error.exit_status(), 1);
}

#[test]
fn the_write_session_ends_ok_and_writes_the_rows() {
    let dir = tempfile::tempdir().unwrap();
    run_book(dir.path(), "shared-3").unwrap();
    let book = dir.path().join("out.xlsx");
    assert!(run_session(
        &dir.path().join("shared-3.ndjson"),
        None,
        &book
    ));
    assert_eq!(
        read_back(&book),
        [
            "date system Compatibility1900",
            "sheet \"Data\"",
            "Data!1: \"number\" | \"first\" | \"second\"",
            "Data!2: 1 | \"row 0000001: the first of two strings in the row\" | \"row 0000001: the second of two strings in the row\"",
            "Data!3: 2 | \"row 0000002: the first of two strings in the row\" | \"row 0000002: the second of two strings in the row\"",
            "Data!4: 3 | \"row 0000003: the first of two strings in the row\" | \"row 0000003: the second of two strings in the row\"",
        ]
    );
}

#[test]
fn the_edit_session_ends_ok_and_writes_minus_1_over_the_number_of_the_sheets_row_n_over_2_plus_1() {
    let dir = tempfile::tempdir().unwrap();
    run_book(dir.path(), "shared-4").unwrap();
    let source = dir.path().join("shared-4.xlsx");
    write_shared_book(&source, 4).unwrap();
    let book = dir.path().join("edited.xlsx");
    assert!(run_session(
        &dir.path().join("shared-4-edit.ndjson"),
        Some(&source),
        &book
    ));
    assert_eq!(
        read_back(&book),
        [
            "date system Compatibility1900",
            "sheet \"Data\"",
            "Data!1: \"number\" | \"first\" | \"second\"",
            "Data!2: 1 | \"row 0000001: the first of two strings in the row\" | \"row 0000001: the second of two strings in the row\"",
            "Data!3: -1 | \"row 0000002: the first of two strings in the row\" | \"row 0000002: the second of two strings in the row\"",
            "Data!4: 3 | \"row 0000003: the first of two strings in the row\" | \"row 0000003: the second of two strings in the row\"",
            "Data!5: 4 | \"row 0000004: the first of two strings in the row\" | \"row 0000004: the second of two strings in the row\"",
        ]
    );
}

#[test]
fn a_session_of_9000_rows_is_split_into_two_rows_lines_the_host_reads_with_its_default_limits() {
    let dir = tempfile::tempdir().unwrap();
    run_book(dir.path(), "shared-9000").unwrap();
    let ops = dir.path().join("shared-9000.ndjson");
    // The first `rows` line takes the header row and the data rows 1 to 8746;
    // the data row 8747 would make it 1,048,576 bytes or more.
    let text = fs::read_to_string(&ops).unwrap();
    let rows_lines = text
        .lines()
        .filter(|line| line.starts_with("{\"op\":\"rows\""))
        .count();
    assert_eq!(rows_lines, 2);
    assert!(text.lines().all(|line| line.len() <= 1_048_575));
    let book = dir.path().join("out.xlsx");
    assert!(run_session(&ops, None, &book));
    let rows = read_back(&book);
    assert_eq!(rows.len(), 2 + 9001);
    // The lines read back start with the date system and the sheet, so the
    // sheet's row r is at index r + 1, and data row k (the sheet's row k + 1)
    // at index k + 2.
    assert_eq!(rows[1], "sheet \"Data\"");
    assert_eq!(rows[2], "Data!1: \"number\" | \"first\" | \"second\"");
    assert_eq!(
        rows[3],
        "Data!2: 1 | \"row 0000001: the first of two strings in the row\" | \"row 0000001: the second of two strings in the row\""
    );
    assert_eq!(
        rows[8749],
        "Data!8748: 8747 | \"row 0008747: the first of two strings in the row\" | \"row 0008747: the second of two strings in the row\""
    );
    assert_eq!(
        rows[9002],
        "Data!9001: 9000 | \"row 0009000: the first of two strings in the row\" | \"row 0009000: the second of two strings in the row\""
    );
}

#[test]
fn run_dispatches_shared_ops() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    let command = ["shared-ops", dir.path().to_str().unwrap(), "shared-2"].map(OsString::from);
    crate::run(&command, &mut out).unwrap();
    assert!(dir.path().join("shared-2.ndjson").is_file());
    assert!(dir.path().join("shared-2-edit.ndjson").is_file());
}
