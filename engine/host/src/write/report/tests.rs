//! `WriteReport`: when a session is `ok`, and the JSON it is written as.

use super::{RowsOp, SheetEntry, StylesPartReport, WriteReport, reaches_fail_on};
use crate::report::{FailOn, Failure};
use xlsx_graft_diagnostics::{
    Diagnostic, Diagnostics, Echo, Location, OpReason, OptionalNumber, TargetApp, TargetFallback,
};

fn with(diagnostics: &[Diagnostic]) -> Diagnostics {
    let mut collected = Diagnostics::new();
    for diagnostic in diagnostics {
        collected.push(diagnostic.clone(), Location::default());
    }
    collected
}

fn error() -> Diagnostic {
    Diagnostic::OpInvalid {
        reason: OpReason::NotObject,
        op: Echo::new(""),
        hint: Echo::new(""),
        max: OptionalNumber(None),
    }
}

fn warning() -> Diagnostic {
    Diagnostic::BestEffortFunctionUnsupported {
        name: Echo::new("FILTER"),
        app: TargetApp::LibreOffice,
        unsupported: Echo::new("24.2"),
        unverified: Echo::new(""),
        requires: Echo::new(""),
        fallback: TargetFallback::Unknown,
        count: 1,
    }
}

#[test]
fn a_session_that_wrote_with_nothing_found_is_ok() {
    let report = WriteReport::finished(Diagnostics::new(), FailOn::Error, None, true);
    assert!(report.ok);
}

#[test]
fn a_session_that_wrote_nothing_is_not_ok() {
    let report = WriteReport::finished(Diagnostics::new(), FailOn::Error, None, false);
    assert!(!report.ok);
}

#[test]
fn an_error_or_a_failure_is_not_ok() {
    let report = WriteReport::finished(with(&[error()]), FailOn::Error, None, true);
    assert!(!report.ok);
    let failure = Some(Failure::io(String::from("it failed")));
    let report = WriteReport::finished(Diagnostics::new(), FailOn::Error, failure, true);
    assert!(!report.ok);
}

#[test]
fn a_warning_is_ok_unless_the_result_fails_on_warnings() {
    let lenient = WriteReport::finished(with(&[warning()]), FailOn::Error, None, true);
    assert!(lenient.ok);
    let strict = WriteReport::finished(with(&[warning()]), FailOn::Warn, None, true);
    assert!(!strict.ok);
}

#[test]
fn the_rules_that_are_not_valid_give_a_result_that_is_not_ok() {
    let report = WriteReport::refused(with(&[error()]).finish(), FailOn::Warn);
    assert!(!report.ok);
    assert_eq!(report.fail_on, FailOn::Warn);
    assert_eq!(report.counts.error, 1);
}

#[test]
fn the_json_has_the_keys_of_a_report_the_carried_ones_after_them_and_the_styles_part_before_the_sheets()
 {
    let report = WriteReport::finished(Diagnostics::new(), FailOn::Error, None, true);
    assert_eq!(
        report.to_json().unwrap(),
        concat!(
            r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#
        )
    );
}

#[test]
fn the_counts_are_those_of_the_diagnostics_listed() {
    let report = WriteReport::finished(with(&[error(), warning()]), FailOn::Error, None, false);
    assert_eq!(report.counts.error, 1);
    assert_eq!(report.counts.warn, 1);
    assert_eq!(report.carried_counts.error, 0);
}

#[test]
fn the_diagnostics_reach_the_fail_on_by_an_error_or_by_a_warning_under_warn() {
    assert!(!reaches_fail_on(&Diagnostics::new(), FailOn::Warn));
    assert!(reaches_fail_on(&with(&[error()]), FailOn::Error));
    assert!(!reaches_fail_on(&with(&[warning()]), FailOn::Error));
    assert!(reaches_fail_on(&with(&[warning()]), FailOn::Warn));
}

#[test]
fn the_sheets_and_the_styles_part_are_in_the_json_only_for_a_result_that_is_ok() {
    let sheets = || {
        vec![
            SheetEntry::added(String::from("Data"), Some((2, 9))),
            SheetEntry::added(String::from("Empty"), None),
            SheetEntry::existing(String::from("B\"x"), None),
            SheetEntry::existing(
                String::from("Ledger"),
                Some((RowsOp::AppendRows, Some((4, 6)))),
            ),
            SheetEntry::existing(String::from("Stock"), Some((RowsOp::ReplaceRows, None))),
        ]
    };
    let counts = Some(StylesPartReport {
        cell_formats: 40,
        cell_formats_added: 3,
    });
    let ok = WriteReport::finished(Diagnostics::new(), FailOn::Error, None, true)
        .described(sheets(), counts);
    let json = serde_json::to_value(&ok).unwrap();
    assert_eq!(
        json["sheets"],
        serde_json::json!([
            {"name": "Data", "added": true, "firstRow": 2, "lastRow": 9, "rowsOp": null},
            {"name": "Empty", "added": true, "firstRow": null, "lastRow": null, "rowsOp": null},
            {"name": "B\"x", "added": false, "firstRow": null, "lastRow": null, "rowsOp": null},
            {"name": "Ledger", "added": false, "firstRow": 4, "lastRow": 6, "rowsOp": "appendRows"},
            {"name": "Stock", "added": false, "firstRow": null, "lastRow": null, "rowsOp": "replaceRows"},
        ])
    );
    assert_eq!(
        json["stylesPart"],
        serde_json::json!({"cellFormats": 40, "cellFormatsAdded": 3})
    );
    assert!(json.get("cellFormatsAdded").is_none());
    let failed = WriteReport::finished(with(&[error()]), FailOn::Error, None, true)
        .described(sheets(), counts);
    assert!(failed.sheets.is_empty());
    assert_eq!(failed.styles_part, None);
    let not_written = WriteReport::finished(Diagnostics::new(), FailOn::Error, None, false);
    let not_written = not_written.described(sheets(), counts);
    assert!(not_written.sheets.is_empty());
    assert_eq!(not_written.styles_part, None);
    // A styles part that could not be counted is `null` in a result that is ok.
    let uncounted = WriteReport::finished(Diagnostics::new(), FailOn::Error, None, true)
        .described(sheets(), None);
    assert_eq!(uncounted.styles_part, None);
    assert_eq!(uncounted.sheets.len(), 5);
}
