//! `write-shared-verified`: the workbook it writes is the one `write-shared`
//! writes, a workbook whose verification finds something the write
//! introduced is an error and leaves the file at the path unchanged, a policy
//! or rules that `prepare_parts` refuses are an error, and `run` returns an
//! error for the command lines it refuses.

use super::{args, entry, read_back};
use crate::write_shared::{check_options, kept, options_from, reaches, verified, write_book_with};
use crate::{FixturesGenError, MAX_ROWS};
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use xlsx_graft_diagnostics::{Diagnostic, Diagnostics, Limit, Location, Severity};
use xlsx_graft_host::{Counts, FailOn, Input, Saved};
use xlsx_graft_spool::TempFiles;
use xlsx_graft_write::WriteLimits;

/// Runs `command` (`write-shared` or `write-shared-verified`) with `words`
/// after it, returning what it printed.
fn run(command: &str, words: &[OsString]) -> Result<String, FixturesGenError> {
    let mut line = vec![OsString::from(command)];
    line.extend_from_slice(words);
    let mut out = Vec::new();
    crate::run(&line, &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn write_shared_verified_prints_the_path_and_writes_the_workbook_write_shared_writes() {
    let plain = tempfile::tempdir().unwrap();
    let verified = tempfile::tempdir().unwrap();
    let words = |dir: &Path| args(&[dir, Path::new("shared-3")]);
    run("write-shared", &words(plain.path())).unwrap();
    let printed = run("write-shared-verified", &words(verified.path())).unwrap();
    let path = verified.path().join("shared-3.xlsx");
    assert_eq!(printed, format!("{}\n", path.display()));
    assert_eq!(fs::read_dir(verified.path()).unwrap().count(), 1);
    assert_eq!(
        read_back(&path),
        read_back(&plain.path().join("shared-3.xlsx"))
    );
    let sheet = "xl/worksheets/sheet2.xml";
    assert_eq!(
        entry(&fs::read(&path).unwrap(), sheet),
        entry(
            &fs::read(plain.path().join("shared-3.xlsx")).unwrap(),
            sheet
        )
    );
}

#[test]
fn a_workbook_whose_verification_finds_what_the_write_introduced_is_an_error_and_the_file_at_the_path_is_unchanged()
 {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shared-3.xlsx");
    fs::write(&path, b"as it was").unwrap();
    // The XML parts of the workbook written are larger than one byte.
    let options = options_from(Input::Bytes(br#"{"maxXmlBytes": 1}"#), Input::Absent).unwrap();
    let error = write_book_with(
        &path,
        3,
        &WriteLimits::default(),
        Some(&options),
        &mut TempFiles::new(),
    )
    .unwrap_err();
    let message = error.to_string();
    assert!(
        message.starts_with("the workbook written fails its verification: "),
        "{message}"
    );
    assert!(message.len() > "the workbook written fails its verification: ".len());
    assert_eq!(fs::read(&path).unwrap(), b"as it was");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

/// A [`Saved`] with `ok` and the findings `introduced`, under `fail_on`.
fn saved(ok: bool, fail_on: FailOn, introduced: Vec<xlsx_graft_host::Record>) -> Saved {
    Saved {
        ok,
        fail_on,
        counts: Counts::default(),
        carried_counts: Counts::default(),
        bytes: None,
        introduced,
        carried: Vec::new(),
    }
}

/// Records of two errors with the same code (`xml_doctype`) and a notice.
fn errors_and_a_notice() -> Vec<xlsx_graft_host::Record> {
    let mut diagnostics = Diagnostics::new();
    for offset in [1, 2] {
        diagnostics.push(Diagnostic::XmlDoctype { offset }, Location::default());
    }
    let truncated = Diagnostic::DiagnosticsTruncated {
        dropped: 3,
        dropped_errors: 0,
        limit: Limit::default_of(1_000),
    };
    diagnostics.push(truncated, Location::default());
    diagnostics.finish()
}

#[test]
fn kept_returns_ok_for_an_ok_saved() {
    assert_eq!(kept(saved(true, FailOn::Error, Vec::new())), Ok(()));
}

#[test]
fn kept_names_each_code_once_and_only_those_as_strong_as_fail_on_for_a_saved_that_is_not_ok() {
    for fail_on in [FailOn::Error, FailOn::Warn] {
        assert_eq!(
            kept(saved(false, fail_on, errors_and_a_notice())),
            Err("the workbook written fails its verification: xml_doctype".to_owned())
        );
    }
}

#[test]
fn kept_says_findings_were_dropped_for_a_saved_that_is_not_ok_and_has_no_finding_as_strong_as_fail_on()
 {
    let message = "the workbook written fails its verification: \
                   findings past maxDiagnostics were dropped";
    assert_eq!(
        kept(saved(false, FailOn::Error, Vec::new())),
        Err(message.to_owned())
    );
    let notices = errors_and_a_notice().split_off(2);
    assert_eq!(
        kept(saved(false, FailOn::Warn, notices)),
        Err(message.to_owned())
    );
}

#[test]
fn reaches_is_true_for_an_error_under_any_fail_on_a_warning_only_under_warn_and_never_for_a_notice()
{
    let table = [
        (Severity::Error, FailOn::Error, true),
        (Severity::Error, FailOn::Warn, true),
        (Severity::Warn, FailOn::Error, false),
        (Severity::Warn, FailOn::Warn, true),
        (Severity::Notice, FailOn::Error, false),
        (Severity::Notice, FailOn::Warn, false),
    ];
    for (severity, fail_on, expected) in table {
        assert_eq!(
            reaches(severity, fail_on),
            expected,
            "{severity:?} {fail_on:?}"
        );
    }
}

#[test]
fn verified_is_false_for_write_shared_true_for_write_shared_verified_and_none_for_other_commands() {
    assert_eq!(verified("write-shared"), Some(false));
    assert_eq!(verified("write-shared-verified"), Some(true));
    for other in ["", "write-shared-", "ops", "Write-Shared"] {
        assert_eq!(verified(other), None, "{other:?}");
    }
}

#[test]
fn check_options_is_some_options_to_verify_with_for_true_and_none_for_false() {
    assert!(check_options(true).unwrap().is_some());
    assert!(check_options(false).unwrap().is_none());
}

#[test]
fn options_from_returns_the_codes_prepare_parts_reports_for_a_policy_or_rules_it_refuses() {
    let policy = options_from(Input::Bytes(br#"{"noSuchKey": 1}"#), Input::Absent).unwrap_err();
    let rules = options_from(Input::Absent, Input::Bytes(br#"{"failOn": "loud"}"#)).unwrap_err();
    for message in [policy, rules] {
        assert!(
            message.starts_with("prepare_parts refuses the policy or the rules: "),
            "{message}"
        );
        assert!(message.ends_with("_invalid"), "{message}");
    }
}

#[test]
fn run_without_exactly_a_directory_and_a_book_returns_the_usage_error() {
    for words in [
        &[][..],
        &[Path::new("a")],
        &[Path::new("a"), Path::new("shared-3"), Path::new("b")],
    ] {
        let error = run("write-shared-verified", &args(words)).unwrap_err();
        assert!(matches!(error, FixturesGenError::Usage), "{error}");
        assert_eq!(error.exit_status(), 2);
    }
}

#[test]
fn run_returns_a_write_shared_book_error_for_a_book_that_is_not_shared_n() {
    let dir = tempfile::tempdir().unwrap();
    let too_many = format!("shared-{}", MAX_ROWS + 1);
    for book in ["rows-3", "shared-0", too_many.as_str()] {
        let error = run(
            "write-shared-verified",
            &args(&[dir.path(), Path::new(book)]),
        )
        .unwrap_err();
        assert!(
            matches!(&error, FixturesGenError::WriteSharedBook(given) if given == book),
            "{error}"
        );
        assert_eq!(error.exit_status(), 2);
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
