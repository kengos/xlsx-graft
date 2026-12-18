//! Unit tests for the crate root: how the command line is read, what
//! `run` writes for it, and the status `exit_status` makes of a run.

use super::{Cli, CliError, Format, Outcome, exit_status, run};
use clap::Parser;
use clap::error::ErrorKind;
use std::io::{self, Write};
use xlsx_graft_core::version;

fn parse(args: &[&str]) -> Cli {
    Cli::try_parse_args(std::iter::once("xlsx-graft").chain(args.iter().copied())).unwrap()
}

fn run_to_string(args: &[&str]) -> String {
    let mut out = Vec::new();
    let outcome = run(&parse(args), &mut io::empty(), &mut out, &mut io::sink()).unwrap();
    assert_eq!(outcome, Outcome::Success);
    String::from_utf8(out).unwrap()
}

#[test]
fn no_arguments_asks_for_nothing_in_text() {
    let cli = parse(&[]);
    assert!(!cli.version);
    assert_eq!(cli.format, Format::Text);
}

#[test]
fn version_is_read_from_the_long_and_the_short_flag() {
    assert!(parse(&["--version"]).version);
    assert!(parse(&["-V"]).version);
}

#[test]
fn format_is_read_on_either_side_of_another_flag() {
    assert_eq!(
        parse(&["--format", "json", "--version"]).format,
        Format::Json
    );
    assert_eq!(parse(&["--version", "--format=json"]).format, Format::Json);
    assert_eq!(parse(&["--format", "text"]).format, Format::Text);
}

#[test]
fn an_unknown_format_is_a_usage_error() {
    let err = Cli::try_parse_from(["xlsx-graft", "--format", "xml"]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidValue);
    assert_eq!(err.exit_code(), 2);
}

#[test]
fn read_takes_a_sheet_by_name_or_by_index_but_not_both() {
    for args in [
        &["read", "book.xlsx"][..],
        &["read", "book.xlsx", "--sheet", "Data"],
        &[
            "read",
            "--sheet-index",
            "2",
            "book.xlsx",
            "--format",
            "json",
        ],
    ] {
        assert!(parse(args).command.is_some());
    }
    let both = [
        "xlsx-graft",
        "read",
        "b.xlsx",
        "--sheet",
        "A",
        "--sheet-index",
        "1",
    ];
    let err = Cli::try_parse_from(both).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::ArgumentConflict);
    assert_eq!(err.exit_code(), 2);
}

#[test]
fn version_is_not_taken_beside_a_command() {
    let err = Cli::try_parse_args(["xlsx-graft", "--version", "read", "b.xlsx"]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::ArgumentConflict);
    assert_eq!(err.exit_code(), 2);
    // `--format` is no argument of the program's to refuse there.
    assert!(Cli::try_parse_args(["xlsx-graft", "--format=json", "read", "b.xlsx"]).is_ok());
}

#[test]
fn a_negative_sheet_index_is_a_usage_error() {
    let err = Cli::try_parse_from(["xlsx-graft", "read", "b.xlsx", "--sheet-index", "-1"]);
    assert_eq!(err.unwrap_err().exit_code(), 2);
}

#[test]
fn version_prints_the_core_version_as_text() {
    assert_eq!(
        run_to_string(&["--version"]),
        format!("xlsx-graft {}\n", version())
    );
}

#[test]
fn version_prints_the_core_version_as_json() {
    assert_eq!(
        run_to_string(&["--version", "--format", "json"]),
        format!("{{\"version\":\"{}\"}}\n", version())
    );
}

#[test]
fn nothing_to_do_prints_the_help() {
    let help = run_to_string(&[]);
    assert!(help.starts_with("Read, verify, create and edit xlsx workbooks"));
    assert!(help.contains("Usage: xlsx-graft"));
    assert!(help.contains("--version"));
    assert!(help.contains("read"));
    assert!(help.contains("--format <FORMAT>"));
    // The help is not a command's output, so --format leaves it text.
    assert_eq!(run_to_string(&["--format", "json"]), help);
}

#[test]
fn a_full_stdout_is_an_error_rather_than_a_panic() {
    for args in [&["--version"][..], &[]] {
        // A zero-length buffer takes no bytes, like a full disk.
        let mut full: &mut [u8] = &mut [];
        let err = run(&parse(args), &mut io::empty(), &mut full, &mut io::sink()).unwrap_err();
        assert!(matches!(err, CliError::Write(e) if e.kind() == io::ErrorKind::WriteZero));
    }
}

#[test]
fn a_stdout_that_fails_only_on_flush_is_an_error_too() {
    /// Takes every byte, then fails to flush them.
    struct FlushFails;

    impl Write for FlushFails {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::StorageFull.into())
        }
    }

    let err = run(
        &parse(&["--version"]),
        &mut io::empty(),
        &mut FlushFails,
        &mut io::sink(),
    )
    .unwrap_err();
    assert!(matches!(err, CliError::Write(e) if e.kind() == io::ErrorKind::StorageFull));
}

#[test]
fn the_status_is_0_on_success_and_1_on_a_failure_with_its_reason() {
    let mut err = Vec::new();
    assert_eq!(exit_status(Ok(Outcome::Success), &mut err), 0);
    assert_eq!(exit_status(Ok(Outcome::Failure), &mut err), 1);
    assert_eq!(exit_status(Ok(Outcome::Invalid), &mut err), 2);
    // A failure the output already says nothing more of.
    assert!(err.is_empty());
    let full = CliError::Write(io::ErrorKind::StorageFull.into());
    assert_eq!(exit_status(Err(full), &mut err), 1);
    let said = String::from_utf8(err).unwrap();
    assert!(said.starts_with("xlsx-graft: failed to write the output: "));
    assert!(said.ends_with('\n'));
}

#[test]
fn a_closed_stdout_is_0_and_says_nothing() {
    let mut err = Vec::new();
    let closed = CliError::Write(io::ErrorKind::BrokenPipe.into());
    assert_eq!(exit_status(Err(closed), &mut err), 0);
    assert!(err.is_empty());
}

#[test]
fn a_reason_stderr_refuses_still_fails_the_run() {
    let full = CliError::Write(io::ErrorKind::StorageFull.into());
    let mut refusing: &mut [u8] = &mut [];
    assert_eq!(exit_status(Err(full), &mut refusing), 1);
}
