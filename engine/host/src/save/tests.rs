//! Tests for the self-verifying save, on the workbooks Excel saved in
//! `fixtures/`: each is verified for its baseline, rewritten by
//! `PackageEdit` (one worksheet part's XML replaced), and saved through
//! `save_verified_path` and `save_verified_bytes`.

use super::{
    Baseline, Saved, SelfVerifyError, baseline_bytes, baseline_of, baseline_path,
    save_verified_bytes, save_verified_path, verified,
};
use crate::support::{FIXTURES, LongGone, assert_said_at_length};
use crate::{FailOn, Input, Options, Prepared, prepare_parts};
use std::io::{self, BufRead, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use xlsx_graft_diagnostics::{Diagnostics, Record};
use xlsx_graft_package::{Limits as PackageLimits, Package, PartName};
use xlsx_graft_spool::{MemorySpool, MemorySpools, Spool, SpoolFactory};
use xlsx_graft_write::{PackageEdit, PartRewriter, WriteError, WriteLimits};

/// The first worksheet's part in every workbook used here.
const SHEET1: &str = "/xl/worksheets/sheet1.xml";

fn fixture(name: &str) -> PathBuf {
    Path::new(FIXTURES).join(name)
}

/// The options the policy and the rules read, which must be valid.
fn options(policy: &str, rules: &str) -> Options {
    let prepared = prepare_parts(
        Input::Bytes(policy.as_bytes()),
        Input::Bytes(rules.as_bytes()),
    );
    let Prepared::Ready(options) = prepared else {
        panic!("{prepared:?}");
    };
    *options
}

/// Rewrites a part's text, replacing the one place `from` occurs with `to`.
struct Replace {
    from: &'static str,
    to: &'static str,
}

impl PartRewriter for Replace {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut text = String::new();
        original.read_to_string(&mut text)?;
        assert_eq!(text.matches(self.from).count(), 1, "{}", self.from);
        out.write_all(text.replacen(self.from, self.to, 1).as_bytes())?;
        Ok(())
    }
}

/// What `write` of a save is: the workbook `input` with `from` replaced by
/// `to` in the first worksheet.
fn rewrite(
    input: Vec<u8>,
    from: &'static str,
    to: &'static str,
) -> impl FnOnce(&mut dyn Write) -> Result<Option<()>, WriteError> {
    move |out| {
        let package = Package::open(
            Cursor::new(input),
            &PackageLimits::default(),
            &mut Diagnostics::new(),
        )
        .unwrap()
        .unwrap();
        let mut edit = PackageEdit::new(package);
        let sheet = PartName::parse(SHEET1).unwrap();
        edit.replace(&sheet, Box::new(Replace { from, to }))
            .unwrap();
        let finished = edit.finish(
            out,
            &mut MemorySpools,
            &WriteLimits::default(),
            &mut Diagnostics::new(),
        )?;
        Ok(finished.map(|_| ()))
    }
}

/// A replacement that leaves the first worksheet as it was (`</sheetData>`
/// occurs once in each fixture used).
const IDENTITY: (&str, &str) = ("</sheetData>", "</sheetData>");
/// Two merged ranges that overlap: a finding the write introduces.
const OVERLAP: (&str, &str) = (
    "</sheetData>",
    "</sheetData><mergeCells count=\"2\"><mergeCell ref=\"A1:B2\"/><mergeCell ref=\"B2:C3\"/></mergeCells>",
);
/// A call of a function that warns when `bestEffort` lists Excel 2016.
const FILTER: (&str, &str) = (
    "</sheetData>",
    "<row r=\"10\"><c r=\"A10\"><f>_xlfn._xlws.FILTER(A1:A3,A1:A3&gt;1)</f></c></row></sheetData>",
);

/// The codes of `records`.
fn codes(records: &[Record]) -> Vec<&str> {
    records
        .iter()
        .map(|r| r.diagnostic.code().as_str())
        .collect()
}

/// A folder holding a copy of the fixture `name`, and the path of the copy.
fn copy_of(name: &str) -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    std::fs::copy(fixture(name), &path).unwrap();
    (folder, path)
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The save of the fixture `name` to a copy of it, by path.
fn saved_path(
    name: &str,
    options: &Options,
    (from, to): (&'static str, &'static str),
) -> (Option<Saved>, Vec<u8>, Vec<u8>) {
    let (folder, path) = copy_of(name);
    let before = std::fs::read(&path).unwrap();
    let baseline = baseline_path(&path, options).unwrap();
    let write = rewrite(before.clone(), from, to);
    let saved = save_verified_path(&path, &baseline, options, write).unwrap();
    assert_eq!(names(folder.path()), [name]);
    (saved, before, std::fs::read(&path).unwrap())
}

/// The save of the fixture `name` to bytes.
fn saved_bytes(
    name: &str,
    options: &Options,
    (from, to): (&'static str, &'static str),
) -> Option<Saved> {
    let input = std::fs::read(fixture(name)).unwrap();
    let baseline = baseline_bytes(&input, options).unwrap();
    let write = rewrite(input, from, to);
    save_verified_bytes(
        &baseline,
        options,
        &mut MemorySpools,
        &WriteLimits::default(),
        write,
    )
    .unwrap()
}

#[test]
fn a_harmless_edit_of_a_macro_workbook_is_kept_and_its_findings_are_carried() {
    let options = options("", "");
    let edit = ("<c r=\"A1\"><v>1</v></c>", "<c r=\"A1\"><v>2</v></c>");
    let (saved, before, after) = saved_path("macro.xlsm", &options, edit);
    let saved = saved.unwrap();
    assert!(saved.ok);
    assert_eq!(saved.fail_on, FailOn::Error);
    assert!(saved.introduced.is_empty());
    assert_eq!(codes(&saved.carried), ["part_denied", "part_denied"]);
    assert_eq!((saved.counts.error, saved.carried_counts.error), (0, 2));
    assert_eq!(saved.bytes, None);
    // The file was replaced by what was written.
    assert_ne!(after, before);
    let report = crate::verify_bytes(&after, &crate::Prepared::Ready(Box::new(options.clone())));
    assert_eq!(report.counts.error, 2);
    // The bytes the other function keeps are the ones the path got.
    let by_bytes = saved_bytes("macro.xlsm", &options, edit).unwrap();
    assert!(by_bytes.ok);
    assert_eq!(by_bytes.bytes.as_deref(), Some(&after[..]));
    assert_eq!(codes(&by_bytes.carried), ["part_denied", "part_denied"]);
    assert_eq!(by_bytes.carried_counts, saved.carried_counts);
}

#[test]
fn a_finding_the_write_introduces_discards_the_output_and_leaves_the_file() {
    let options = options("", "");
    let (saved, before, after) = saved_path("macro.xlsm", &options, OVERLAP);
    let saved = saved.unwrap();
    assert!(!saved.ok);
    assert_eq!(codes(&saved.introduced), ["merged_cells_overlap"]);
    assert_eq!((saved.counts.error, saved.carried_counts.error), (1, 2));
    assert_eq!(saved.bytes, None);
    assert_eq!(after, before);
    let by_bytes = saved_bytes("macro.xlsm", &options, OVERLAP).unwrap();
    assert!(!by_bytes.ok);
    assert_eq!(codes(&by_bytes.introduced), ["merged_cells_overlap"]);
    assert_eq!(by_bytes.bytes, None);
}

#[test]
fn fail_on_decides_whether_an_introduced_warning_fails_the_save() {
    let rules = r#"{"bestEffort": ["excel 2016"]}"#;
    let lenient = options("", rules);
    let saved = saved_bytes("merged.xlsx", &lenient, FILTER).unwrap();
    assert!(saved.ok, "{:?}", saved.introduced);
    assert!(saved.counts.warn > 0);
    assert_eq!(saved.counts.error, 0);
    assert!(saved.bytes.is_some());
    let strict = options("", r#"{"bestEffort": ["excel 2016"], "failOn": "warn"}"#);
    let saved = saved_bytes("merged.xlsx", &strict, FILTER).unwrap();
    assert!(!saved.ok);
    assert_eq!(saved.fail_on, FailOn::Warn);
    assert!(saved.counts.warn > 0);
    assert_eq!(saved.bytes, None);
}

#[test]
fn findings_dropped_past_the_limit_fail_the_save_by_their_severity() {
    // Errors dropped: macro.xlsm has two, and one is listed.
    let few = options(r#"{"maxDiagnostics": 1}"#, "");
    let saved = saved_bytes("macro.xlsm", &few, IDENTITY).unwrap();
    assert!(!saved.ok);
    assert_eq!(saved.bytes, None);
    // The notice that says findings were dropped is introduced and is a
    // notice, so only the dropped count fails the save.
    assert_eq!(codes(&saved.introduced), ["diagnostics_truncated"]);
    // Warnings dropped: dynamic-array.xlsx has warnings and no error.
    let rules = r#"{"bestEffort": ["excel 2016"]}"#;
    let lenient = options(r#"{"maxDiagnostics": 1}"#, rules);
    let saved = saved_bytes("dynamic-array.xlsx", &lenient, IDENTITY).unwrap();
    assert!(saved.ok);
    assert_eq!(codes(&saved.introduced), ["diagnostics_truncated"]);
    let strict = options(
        r#"{"maxDiagnostics": 1}"#,
        r#"{"bestEffort": ["excel 2016"], "failOn": "warn"}"#,
    );
    let saved = saved_bytes("dynamic-array.xlsx", &strict, IDENTITY).unwrap();
    assert!(!saved.ok);
    assert_eq!(codes(&saved.introduced), ["diagnostics_truncated"]);
}

#[test]
fn a_write_that_gives_nothing_gives_nothing_and_the_file_is_as_it_was() {
    let options = options("", "");
    let (folder, path) = copy_of("table.xlsx");
    let before = std::fs::read(&path).unwrap();
    let baseline = baseline_path(&path, &options).unwrap();
    let saved = save_verified_path(&path, &baseline, &options, |out| {
        out.write_all(b"partial")?;
        Ok(None)
    });
    assert!(matches!(saved, Ok(None)));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(names(folder.path()), ["table.xlsx"]);
    let saved = save_verified_bytes(
        &baseline,
        &options,
        &mut MemorySpools,
        &WriteLimits::default(),
        |_| Ok(None),
    );
    assert!(matches!(saved, Ok(None)));
}

#[test]
fn a_write_that_fails_is_a_write_error_and_the_file_is_as_it_was() {
    let options = options("", "");
    let (folder, path) = copy_of("table.xlsx");
    let before = std::fs::read(&path).unwrap();
    let baseline = Baseline::empty();
    let saved = save_verified_path(&path, &baseline, &options, |_| Err(WriteError::Unusable));
    assert!(
        matches!(saved, Err(SelfVerifyError::Write(WriteError::Unusable))),
        "{saved:?}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(names(folder.path()), ["table.xlsx"]);
    let saved = save_verified_bytes(
        &baseline,
        &options,
        &mut MemorySpools,
        &WriteLimits::default(),
        |_| Err(WriteError::Unusable),
    );
    assert!(
        matches!(saved, Err(SelfVerifyError::Write(WriteError::Unusable))),
        "{saved:?}"
    );
}

#[test]
fn a_baseline_of_a_file_that_cannot_be_opened_is_a_report_with_an_io_error() {
    let options = options("", "");
    let folder = tempfile::tempdir().unwrap();
    for path in [
        folder.path().join("missing.xlsx"),
        folder.path().to_path_buf(),
    ] {
        let report = baseline_path(&path, &options).unwrap_err();
        assert!(!report.ok);
        assert_eq!(report.fail_on, FailOn::Error);
        assert_eq!(report.error.as_ref().unwrap().code, "io");
        assert!(report.diagnostics.is_empty());
    }
}

#[test]
fn a_baseline_of_bytes_that_are_not_a_zip_holds_the_zip_finding_of_those_bytes() {
    let options = options("", "");
    let baseline = baseline_bytes(b"not a zip", &options).unwrap();
    assert_eq!(
        (baseline.dropped_errors(), baseline.dropped_warnings()),
        (0, 0)
    );
    // Compared with the findings of the same bytes, every one is carried.
    let found = verified(&mut Cursor::new(b"not a zip"), &options).unwrap();
    let compared = baseline.compare(found);
    assert!(compared.introduced.is_empty());
    assert_eq!(codes(&compared.carried), ["not_a_zip"]);
}

/// A reader that fails.
struct Failing;

impl Read for Failing {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the disk went away"))
    }
}

impl Seek for Failing {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        Err(io::Error::other("the disk went away"))
    }
}

#[test]
fn a_baseline_of_a_reader_that_fails_is_a_report_with_an_io_error() {
    let report = baseline_of(&mut Failing, &options("", "")).unwrap_err();
    assert!(!report.ok);
    let error = report.error.unwrap();
    assert_eq!(error.code, "io");
    assert!(
        error.message.contains("the disk went away"),
        "{}",
        error.message
    );
}

#[test]
fn a_baseline_of_a_reader_that_fails_at_length_has_it_whole_in_the_detail() {
    let report = baseline_of(&mut LongGone, &options("", "")).unwrap_err();
    assert_said_at_length(
        &report.error.unwrap(),
        "the package could not be read: reading the package failed: ",
    );
}

/// A spool that appends but cannot be read.
struct Unreadable(MemorySpool);

impl Spool for Unreadable {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.0.append(bytes)
    }

    fn read_exact_at(&mut self, _: u64, _: &mut [u8]) -> io::Result<()> {
        Err(io::Error::other("the disk went away"))
    }
}

struct UnreadableSpools;

impl SpoolFactory for UnreadableSpools {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        Ok(Box::new(Unreadable(MemorySpool::new())))
    }
}

#[test]
fn an_output_that_cannot_be_read_back_is_a_verify_error() {
    let options = options("", "");
    let limits = WriteLimits {
        part_spill_bytes: 0,
        ..WriteLimits::default()
    };
    let saved = save_verified_bytes(
        &Baseline::empty(),
        &options,
        &mut UnreadableSpools,
        &limits,
        |out| {
            out.write_all(&vec![b'x'; 300_000])?;
            Ok(Some(()))
        },
    );
    assert!(
        matches!(saved, Err(SelfVerifyError::Verify(_))),
        "{saved:?}"
    );
}

#[test]
fn the_limit_of_the_caller_is_where_the_output_is_spilled_to_a_spool() {
    #[derive(Default)]
    struct Counting(usize);
    impl SpoolFactory for Counting {
        fn create(&mut self) -> io::Result<Box<dyn Spool>> {
            self.0 += 1;
            MemorySpools.create()
        }
    }
    let options = options("", "");
    let input = std::fs::read(fixture("table.xlsx")).unwrap();
    let baseline = baseline_bytes(&input, &options).unwrap();
    for (limit, created) in [(0, 1), (u64::MAX, 0)] {
        let mut spools = Counting::default();
        let limits = WriteLimits {
            part_spill_bytes: limit,
            ..WriteLimits::default()
        };
        let write = rewrite(input.clone(), IDENTITY.0, IDENTITY.1);
        let saved = save_verified_bytes(&baseline, &options, &mut spools, &limits, write).unwrap();
        assert!(saved.unwrap().ok);
        assert_eq!(spools.0, created, "{limit}");
    }
}

#[test]
fn a_strict_save_with_nothing_introduced_and_nothing_dropped_is_ok() {
    let strict = options("", r#"{"failOn": "warn"}"#);
    let saved = saved_bytes("table.xlsx", &strict, IDENTITY).unwrap();
    assert!(saved.ok);
    assert_eq!(saved.fail_on, FailOn::Warn);
    assert!(saved.introduced.is_empty() && saved.carried.is_empty());
    assert!(saved.bytes.is_some());
}
