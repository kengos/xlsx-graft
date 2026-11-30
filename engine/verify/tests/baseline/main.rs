//! `Baseline` over workbooks in the repository's `fixtures/` folder: each is
//! verified, edited with `xlsx-graft-write`'s `PackageEdit` (one worksheet
//! part's XML rewritten), written, verified again and compared with the
//! input's `Baseline`, so a finding the write adds is `introduced` and one
//! the input already had is `carried`.
//!
//! `fixtures/` is outside the crate: the tests read the workbooks from disk
//! when they run, and do not embed them in the test binary.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test binary: a panic is how a failing case reports"
)]

use std::io::{BufRead, Cursor, Write};
use std::path::{Path, PathBuf};
use xlsx_graft_diagnostics::{Diagnostics, Record};
use xlsx_graft_package::{Limits as PackageLimits, Package, PartName};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_verify::{
    Baseline, Compared, DefaultFunctions, Limits, Rules, Targets, verify as run_verify,
};
use xlsx_graft_write::{PackageEdit, PartRewriter, WriteError, WriteLimits};

/// The first worksheet's part in every workbook used here.
const SHEET1: &str = "/xl/worksheets/sheet1.xml";

/// The repository's `fixtures/` folder.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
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

/// What `verify` pushes for the workbook in `bytes`, with the engine's
/// defaults.
fn verified(bytes: &[u8]) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    run_verify(
        Cursor::new(bytes),
        &Limits::default(),
        &Rules::default(),
        &DefaultFunctions,
        &Targets::default(),
        &mut diagnostics,
    )
    .unwrap();
    diagnostics
}

/// Writes the workbook `file` of `fixtures/` with the part `SHEET1`
/// rewritten (`from` replaced by `to`), verifies the input and the output,
/// and compares them.
fn edited(file: &str, from: &'static str, to: &'static str) -> Compared {
    let input = std::fs::read(folder().join(file)).unwrap();
    let baseline = Baseline::from_diagnostics(&verified(&input));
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
    let mut written = Diagnostics::new();
    let output = edit
        .finish(
            Vec::new(),
            &mut MemorySpools,
            &WriteLimits::default(),
            &mut written,
        )
        .unwrap();
    assert!(written.records().is_empty());
    baseline.compare(verified(&output.unwrap()))
}

/// The records as `code part place` lines.
fn lines(records: &[Record]) -> Vec<String> {
    let text = |value: &Option<xlsx_graft_diagnostics::Echo>| {
        value
            .as_ref()
            .map_or(String::new(), |v| v.as_str().to_owned())
    };
    records
        .iter()
        .map(|r| {
            let (part, place) = (text(&r.location.part), text(&r.location.place));
            format!("{} {part} {place}", r.diagnostic.code().as_str())
        })
        .collect()
}

/// The `count` argument of a finding that has one (`function_dangerous`,
/// `target_function_unsupported`: how many times the function is called), as
/// the JSON the engine reports.
fn count(record: &Record) -> u64 {
    serde_json::to_value(record).unwrap()["args"]["count"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_harmless_edit_of_a_macro_workbook_carries_the_macro_findings() {
    let compared = edited(
        "macro.xlsm",
        "<c r=\"A1\"><v>1</v></c>",
        "<c r=\"A1\"><v>2</v></c>",
    );
    assert_eq!(
        lines(&compared.carried),
        [
            "part_denied /xl/workbook.xml ",
            "part_denied /xl/vbaProject.bin "
        ]
    );
    assert!(compared.introduced.is_empty());
    assert_eq!((compared.dropped_errors, compared.dropped_warnings), (0, 0));
}

#[test]
fn a_harmless_edit_of_an_external_link_workbook_carries_its_findings() {
    let compared = edited(
        "external-link.xlsx",
        "<c r=\"B1\" t=\"str\"><f>[1]Sheet1!$B$1</f><v>ext</v></c>",
        "<c r=\"B1\" t=\"str\"><f>[1]Sheet1!$B$1</f><v>changed</v></c>",
    );
    assert_eq!(
        lines(&compared.carried),
        [
            "part_denied /xl/externalLinks/externalLink1.xml ",
            "formula_denied /xl/worksheets/sheet1.xml A1"
        ]
    );
    assert!(compared.introduced.is_empty());
    assert_eq!((compared.dropped_errors, compared.dropped_warnings), (0, 0));
}

#[test]
fn overlapping_merged_cells_written_into_a_macro_workbook_are_introduced() {
    let compared = edited(
        "macro.xlsm",
        "</sheetData>",
        "</sheetData><mergeCells count=\"2\"><mergeCell ref=\"A1:B2\"/><mergeCell ref=\"B2:C3\"/></mergeCells>",
    );
    assert_eq!(
        lines(&compared.introduced),
        ["merged_cells_overlap /xl/worksheets/sheet1.xml "]
    );
    assert_eq!(
        lines(&compared.carried),
        [
            "part_denied /xl/workbook.xml ",
            "part_denied /xl/vbaProject.bin "
        ]
    );
}

#[test]
fn a_second_call_of_a_dangerous_function_changes_its_count_so_it_is_introduced() {
    let compared = edited(
        "formulas.xlsx",
        "</sheetData>",
        "<row r=\"40\"><c r=\"H40\"><f>_xlfn.WEBSERVICE(\"https://example.com\")</f></c></row></sheetData>",
    );
    // Both findings of WEBSERVICE changed their count, from 1 to 2, at the
    // first call (H24), so both are introduced and neither is carried.
    for code in ["function_dangerous", "target_function_unsupported"] {
        let introduced: Vec<&Record> = (compared.introduced.iter())
            .filter(|r| r.diagnostic.code().as_str() == code)
            .collect();
        assert_eq!(introduced.len(), 1, "{code}");
        assert_eq!(count(introduced[0]), 2, "{code}");
        assert_eq!(
            introduced[0].location.place.as_ref().unwrap().as_str(),
            "H24",
            "{code}"
        );
        assert!(
            !lines(&compared.carried)
                .iter()
                .any(|line| line.starts_with(code)),
            "{code}"
        );
    }
}

#[test]
fn a_denied_function_written_into_a_workbook_with_no_findings_is_introduced() {
    let input = std::fs::read(folder().join("merged.xlsx")).unwrap();
    assert!(verified(&input).records().is_empty());
    let compared = edited(
        "merged.xlsx",
        "</sheetData>",
        "<row r=\"10\"><c r=\"A10\"><f>_xlfn.WEBSERVICE(\"https://example.com\")</f></c></row></sheetData>",
    );
    assert!(compared.carried.is_empty());
    assert!(
        lines(&compared.introduced)
            .contains(&"function_dangerous /xl/worksheets/sheet1.xml A10".to_owned())
    );
    assert_eq!((compared.dropped_errors, compared.dropped_warnings), (0, 0));
}
