//! Unit tests for `Diagnostics`: the order it keeps, and the limit at exactly
//! its value and one past it.

use super::Diagnostics;
use crate::{Diagnostic, Limit, Location};

/// Any diagnostic, to fill a collector with: `n` tells them apart.
fn filler(n: u64) -> Diagnostic {
    Diagnostic::DiagnosticsTruncated {
        dropped: n,
        dropped_errors: 0,
        limit: Limit::default_of(0),
    }
}

fn filled(mut diagnostics: Diagnostics, count: u64) -> Diagnostics {
    (0..count).for_each(|n| diagnostics.push(filler(n), Location::default()));
    diagnostics
}

#[test]
fn a_new_collector_is_empty() {
    let diagnostics = Diagnostics::default();
    assert_eq!(diagnostics, Diagnostics::new());
    assert!(diagnostics.records().is_empty());
    assert_eq!(diagnostics.dropped(), 0);
    assert!(!diagnostics.has_errors());
    assert!(diagnostics.finish().is_empty());
}

#[test]
fn records_keep_the_order_they_were_pushed_in() {
    let mut diagnostics = Diagnostics::new();
    diagnostics.push(filler(1), Location::default().with_part("/a"));
    diagnostics.push(filler(2), Location::default().with_part("/b"));
    let records = diagnostics.finish();
    assert_eq!(
        records
            .iter()
            .map(|r| r.diagnostic.clone())
            .collect::<Vec<_>>(),
        [filler(1), filler(2)]
    );
    assert_eq!(records[1].location, Location::default().with_part("/b"));
}

#[test]
fn the_origin_is_the_line_that_pushed() {
    let mut diagnostics = Diagnostics::new();
    let line = line!() + 1;
    diagnostics.push(filler(1), Location::default());
    assert_eq!(
        diagnostics.records()[0].origin(),
        format!("{}:{line}", file!())
    );
}

#[test]
fn exactly_the_default_limit_is_kept_without_a_notice() {
    let diagnostics = filled(Diagnostics::new(), 1_000);
    assert_eq!(diagnostics.records().len(), 1_000);
    assert_eq!(diagnostics.dropped(), 0);
    let records = diagnostics.finish();
    assert_eq!(records.len(), 1_000);
    assert_eq!(records[999].diagnostic, filler(999));
}

#[test]
fn one_past_the_default_limit_is_dropped_and_noticed_last() {
    let diagnostics = filled(Diagnostics::new(), 1_001);
    assert_eq!(diagnostics.records().len(), 1_000);
    assert_eq!(diagnostics.dropped(), 1);
    let records = diagnostics.finish();
    assert_eq!(records.len(), 1_001);
    assert_eq!(records[999].diagnostic, filler(999));
    assert_eq!(
        records[1_000].diagnostic,
        Diagnostic::DiagnosticsTruncated {
            dropped: 1,
            dropped_errors: 0,
            limit: Limit::default_of(1_000)
        }
    );
    assert_eq!(records[1_000].location, Location::default());
}

#[test]
fn the_notice_counts_every_dropped_diagnostic() {
    let records = filled(Diagnostics::with_limit(Limit::default_of(2)), 7).finish();
    assert_eq!(records.len(), 3);
    assert_eq!(
        records[2].diagnostic,
        Diagnostic::DiagnosticsTruncated {
            dropped: 5,
            dropped_errors: 0,
            limit: Limit::default_of(2)
        }
    );
}

#[test]
fn the_notice_origin_is_the_line_that_finished() {
    let diagnostics = filled(Diagnostics::with_limit(Limit::default_of(0)), 1);
    let line = line!() + 1;
    let records = diagnostics.finish();
    assert_eq!(records[0].origin(), format!("{}:{line}", file!()));
}

#[test]
fn a_warning_is_remembered_whether_it_was_kept_or_dropped() {
    let warning = || Diagnostic::BestEffortFunctionUnsupported {
        name: crate::Echo::new("XLOOKUP"),
        app: crate::TargetApp::Excel,
        unsupported: crate::Echo::new("2016"),
        unverified: crate::Echo::new(""),
        requires: crate::Echo::new(""),
        fallback: crate::TargetFallback::NameError,
        count: 1,
    };
    let mut kept = Diagnostics::new();
    assert!(!kept.has_warnings());
    kept.push(filler(0), Location::default());
    assert!(!kept.has_warnings());
    kept.push(warning(), Location::default());
    assert!(kept.has_warnings());
    let mut dropped = Diagnostics::with_limit(Limit::default_of(0));
    dropped.push(warning(), Location::default());
    assert!(dropped.has_warnings());
    assert!(dropped.records().is_empty());
}

#[test]
fn a_dropped_warning_and_a_dropped_error_are_counted_apart_from_a_dropped_notice() {
    let warning = Diagnostic::BestEffortFunctionUnsupported {
        name: crate::Echo::new("XLOOKUP"),
        app: crate::TargetApp::Excel,
        unsupported: crate::Echo::new("2016"),
        unverified: crate::Echo::new(""),
        requires: crate::Echo::new(""),
        fallback: crate::TargetFallback::NameError,
        count: 1,
    };
    let error = Diagnostic::ZipEntryOverlapsDirectory {};
    let mut diagnostics = Diagnostics::with_limit(Limit::default_of(1));
    // The one record kept is a warning, so only what follows is dropped.
    diagnostics.push(warning.clone(), Location::default());
    assert_eq!(diagnostics.dropped_warnings(), 0);
    diagnostics.push(error, Location::default());
    assert_eq!(
        (diagnostics.dropped_errors(), diagnostics.dropped_warnings()),
        (1, 0)
    );
    diagnostics.push(warning, Location::default());
    assert_eq!(
        (diagnostics.dropped_errors(), diagnostics.dropped_warnings()),
        (1, 1)
    );
    diagnostics.push(filler(0), Location::default());
    assert_eq!(diagnostics.dropped(), 3);
    assert_eq!(
        (diagnostics.dropped_errors(), diagnostics.dropped_warnings()),
        (1, 1)
    );
}

#[test]
fn nothing_is_counted_as_dropped_at_the_limit_and_the_next_error_is() {
    let warning = Diagnostic::BestEffortFunctionUnsupported {
        name: crate::Echo::new("XLOOKUP"),
        app: crate::TargetApp::Excel,
        unsupported: crate::Echo::new("2016"),
        unverified: crate::Echo::new(""),
        requires: crate::Echo::new(""),
        fallback: crate::TargetFallback::NameError,
        count: 1,
    };
    let error = Diagnostic::ZipEntryOverlapsDirectory {};
    let mut diagnostics = Diagnostics::with_limit(Limit::default_of(3));
    diagnostics.push(error.clone(), Location::default());
    diagnostics.push(warning, Location::default());
    diagnostics.push(error.clone(), Location::default());
    assert_eq!(diagnostics.records().len(), 3);
    assert_eq!(
        (
            diagnostics.dropped(),
            diagnostics.dropped_errors(),
            diagnostics.dropped_warnings()
        ),
        (0, 0, 0)
    );
    diagnostics.push(error, Location::default());
    assert_eq!(
        (
            diagnostics.dropped(),
            diagnostics.dropped_errors(),
            diagnostics.dropped_warnings()
        ),
        (1, 1, 0)
    );
}

#[test]
fn a_diagnostic_pushed_as_kept_is_listed_past_the_limit_and_is_not_counted_as_dropped() {
    let mut diagnostics = filled(Diagnostics::with_limit(Limit::default_of(2)), 3);
    diagnostics.push_kept(filler(9), Location::default());
    assert_eq!(diagnostics.dropped(), 1);
    let records = diagnostics.finish();
    let listed: Vec<_> = records.iter().map(|r| r.diagnostic.clone()).collect();
    assert_eq!(listed[..3], [filler(0), filler(1), filler(9)]);
    assert_eq!(records.len(), 4);
}

#[test]
fn a_diagnostic_pushed_as_kept_counts_its_severity_and_has_the_caller_as_its_origin() {
    let mut diagnostics = Diagnostics::with_limit(Limit::default_of(0));
    let line = line!() + 1;
    diagnostics.push_kept(filler(1), Location::default());
    assert_eq!(diagnostics.records().len(), 1);
    assert_eq!(
        diagnostics.records()[0].origin(),
        format!("{}:{line}", file!())
    );
}
