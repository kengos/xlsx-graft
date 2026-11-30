//! Unit tests for `Baseline`: what counts as the same finding, the multiset
//! count, and the dropped counts.

use super::Baseline;
use xlsx_graft_diagnostics::{Diagnostic, Diagnostics, Echo, Limit, Location};

/// A `function_dangerous` finding of `WEBSERVICE` called `count` times.
fn dangerous(count: u64) -> Diagnostic {
    Diagnostic::FunctionDangerous {
        name: Echo::new("WEBSERVICE"),
        reason: Echo::new("it reads from the network"),
        count,
    }
}

/// A warning (`best_effort_function_unsupported`).
fn warning() -> Diagnostic {
    Diagnostic::BestEffortFunctionUnsupported {
        name: Echo::new("XLOOKUP"),
        app: xlsx_graft_diagnostics::TargetApp::Excel,
        unsupported: Echo::new("2016"),
        unverified: Echo::new(""),
        requires: Echo::new(""),
        fallback: xlsx_graft_diagnostics::TargetFallback::NameError,
        count: 1,
    }
}

fn at(place: &str) -> Location {
    Location::default()
        .with_part("/xl/worksheets/sheet1.xml")
        .with_place(place)
}

/// A collector holding `findings`, in order.
fn holding(findings: &[(Diagnostic, Location)]) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    for (diagnostic, location) in findings {
        diagnostics.push(diagnostic.clone(), location.clone());
    }
    diagnostics
}

fn codes(records: &[xlsx_graft_diagnostics::Record]) -> Vec<&'static str> {
    records
        .iter()
        .map(|r| r.diagnostic.code().as_str())
        .collect()
}

#[test]
fn an_empty_baseline_introduces_every_finding() {
    let compared =
        Baseline::empty().compare(holding(&[(dangerous(1), at("A1")), (warning(), at("A2"))]));
    assert_eq!(compared.introduced.len(), 2);
    assert!(compared.carried.is_empty());
    assert_eq!((compared.dropped_errors, compared.dropped_warnings), (0, 0));
    assert_eq!(Baseline::default(), Baseline::empty());
    assert_eq!(
        (
            Baseline::empty().dropped_errors(),
            Baseline::empty().dropped_warnings()
        ),
        (0, 0)
    );
}

#[test]
fn the_same_finding_pushed_from_another_line_is_carried() {
    let baseline = Baseline::from_diagnostics(&holding(&[(dangerous(1), at("A1"))]));
    let mut output = Diagnostics::new();
    output.push(dangerous(1), at("A1"));
    let compared = baseline.compare(output);
    assert_eq!(codes(&compared.carried), ["function_dangerous"]);
    assert!(compared.introduced.is_empty());
}

#[test]
fn findings_are_counted_as_a_multiset() {
    let one = Baseline::from_diagnostics(&holding(&[(dangerous(1), at("A1"))]));
    let compared = one.compare(holding(&[
        (dangerous(1), at("A1")),
        (dangerous(1), at("A1")),
    ]));
    assert_eq!((compared.carried.len(), compared.introduced.len()), (1, 1));
    let two = Baseline::from_diagnostics(&holding(&[
        (dangerous(1), at("A1")),
        (dangerous(1), at("A1")),
    ]));
    let compared = two.compare(holding(&[(dangerous(1), at("A1"))]));
    assert_eq!((compared.carried.len(), compared.introduced.len()), (1, 0));
}

#[test]
fn a_change_of_any_field_of_the_location_makes_a_finding_introduced() {
    // A location from the value of each of its six fields, in the order of
    // `Location`'s fields.
    let location = |values: [&str; 6]| {
        Location::default()
            .with_entry(values[0])
            .with_part(values[1])
            .with_relationship_id(values[2])
            .with_rels_part(values[3])
            .with_place(values[4])
            .with_defined_name(values[5])
    };
    let base = ["e", "p", "r", "rp", "pl", "n"];
    let baseline = Baseline::from_diagnostics(&holding(&[(dangerous(1), location(base))]));
    for field in 0..base.len() {
        let mut changed = base;
        changed[field] = "changed";
        let compared = baseline.compare(holding(&[(dangerous(1), location(changed))]));
        assert_eq!(
            (compared.carried.len(), compared.introduced.len()),
            (0, 1),
            "field {field}"
        );
    }
    let compared = baseline.compare(holding(&[(dangerous(1), location(base))]));
    assert_eq!((compared.carried.len(), compared.introduced.len()), (1, 0));
}

#[test]
fn a_change_of_an_argument_makes_a_finding_introduced() {
    let baseline = Baseline::from_diagnostics(&holding(&[(dangerous(1), at("A1"))]));
    let compared = baseline.compare(holding(&[(dangerous(2), at("A1"))]));
    assert_eq!((compared.carried.len(), compared.introduced.len()), (0, 1));
}

#[test]
fn the_order_of_each_list_is_the_order_of_the_output() {
    let baseline = Baseline::from_diagnostics(&holding(&[
        (dangerous(1), at("A1")),
        (dangerous(1), at("A2")),
    ]));
    let compared = baseline.compare(holding(&[
        (warning(), at("B1")),
        (dangerous(1), at("A2")),
        (warning(), at("B2")),
        (dangerous(1), at("A1")),
    ]));
    let places = |records: &[xlsx_graft_diagnostics::Record]| -> Vec<Echo> {
        (records.iter())
            .map(|r| r.location.place.clone().unwrap())
            .collect()
    };
    assert_eq!(
        places(&compared.introduced),
        [Echo::new("B1"), Echo::new("B2")]
    );
    assert_eq!(
        places(&compared.carried),
        [Echo::new("A2"), Echo::new("A1")]
    );
}

#[test]
fn the_dropped_counts_of_the_output_are_copied_and_its_notice_is_introduced() {
    let mut output = Diagnostics::with_limit(Limit::default_of(1));
    output.push(dangerous(1), at("A1"));
    output.push(dangerous(1), at("A2"));
    output.push(warning(), at("A3"));
    output.push(warning(), at("A4"));
    // A baseline that holds the finding of A1 carries it, but the notice
    // that follows is not in any baseline.
    let baseline = Baseline::from_diagnostics(&holding(&[(dangerous(1), at("A1"))]));
    let compared = baseline.compare(output);
    assert_eq!((compared.dropped_errors, compared.dropped_warnings), (1, 2));
    assert_eq!(codes(&compared.carried), ["function_dangerous"]);
    assert_eq!(codes(&compared.introduced), ["diagnostics_truncated"]);
}

#[test]
fn a_baseline_copies_the_dropped_counts_of_the_input_and_not_its_notice() {
    let mut input = Diagnostics::with_limit(Limit::default_of(1));
    input.push(dangerous(1), at("A1"));
    input.push(dangerous(1), at("A2"));
    input.push(dangerous(1), at("A3"));
    input.push(warning(), at("A4"));
    let baseline = Baseline::from_diagnostics(&input);
    assert_eq!(
        (baseline.dropped_errors(), baseline.dropped_warnings()),
        (2, 1)
    );
    // Only the one record kept is in the baseline. The notice below is what
    // the input's collector makes when it finishes (3 dropped, 2 of them
    // errors, limit 1); were it in the baseline, it would be carried.
    let compared = baseline.compare(holding(&[
        (dangerous(1), at("A1")),
        (
            Diagnostic::DiagnosticsTruncated {
                dropped: 3,
                dropped_errors: 2,
                limit: Limit::default_of(1),
            },
            Location::default(),
        ),
    ]));
    assert_eq!(codes(&compared.carried), ["function_dangerous"]);
    assert_eq!(codes(&compared.introduced), ["diagnostics_truncated"]);
}
