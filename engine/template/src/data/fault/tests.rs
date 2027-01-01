//! Unit tests for what docdefs' errors are reported as: each kind of error,
//! and those that no document gives with the docdefs of today, a size docdefs
//! itself refuses and a limit this crate does not know.

use super::*;
use crate::DataLimits;
use xlsx_graft_diagnostics::{Diagnostic, LimitSource};

/// The limits with the size of the params at 8.
fn limits() -> InForce {
    DataLimits {
        max_params_bytes: Limit::policy_of(8),
        ..DataLimits::default()
    }
    .in_force()
}

#[test]
fn a_syntax_error_is_malformed_at_its_line() {
    let error = Error::Syntax {
        what: "params",
        line: 2,
        column: 5,
        message: docdefs::Echo::new("unclosed"),
    };
    assert_eq!(
        of_error(DataDocument::Params, error, &limits()),
        Diagnostic::ParamsInvalid {
            key: Echo::new(""),
            reason: DataReason::Malformed,
            detail: Echo::new("unclosed"),
            line: OptionalNumber(Some(2)),
            column: OptionalNumber(Some(5)),
        }
    );
}

/// Every reason of docdefs but a number that is not finite is one, whether
/// this crate knows it or not.
#[test]
fn a_located_error_has_its_key_and_no_line_when_docdefs_has_none() {
    for (theirs, ours) in [
        (Reason::NonFinite, DataReason::NonFinite),
        (Reason::UnknownKey, DataReason::NotAllowed),
        (Reason::Shape, DataReason::NotAllowed),
    ] {
        for (path, key) in [("a.b", "a.b"), (".", ""), ("..", "..")] {
            let error = Error::Located {
                what: "definitions",
                path: docdefs::Echo::new(path),
                line: 0,
                column: 0,
                reason: theirs,
                message: docdefs::Echo::new("wrong"),
            };
            assert_eq!(
                of_error(DataDocument::Definitions, error, &limits()),
                Diagnostic::DefinitionsInvalid {
                    key: Echo::new(key),
                    reason: ours,
                    detail: Echo::new("wrong"),
                    line: OptionalNumber(None),
                    column: OptionalNumber(None),
                }
            );
        }
    }
}

#[test]
fn a_count_docdefs_gives_is_what_the_document_needs() {
    let error = Error::OverLimit {
        what: "definitions",
        limit: docdefs::Limit::EnumValues,
        most: 256,
        given: Some(300),
        path: Some(docdefs::Echo::new("properties.a")),
        line: 0,
        column: 0,
        message: docdefs::Echo::new("too many"),
    };
    assert_eq!(
        of_error(DataDocument::Definitions, error, &limits()),
        Diagnostic::DefinitionsLimitExceeded {
            key: Echo::new("properties.a"),
            exceeded: DataLimit::EnumValues,
            detail: Echo::new("too many"),
            needed: 300,
            limit: Limit::default_of(256),
            line: OptionalNumber(None),
            column: OptionalNumber(None),
        }
    );
}

/// docdefs' error for a document over its size.
fn over_size(given: Option<usize>) -> Error {
    Error::OverLimit {
        what: "params",
        limit: docdefs::Limit::InputBytes,
        most: 8,
        given,
        path: None,
        line: 0,
        column: 0,
        message: docdefs::Echo::new("too large"),
    }
}

/// The size is checked before docdefs reads, so this is for a docdefs that
/// counts it another way.
#[test]
fn a_size_that_docdefs_refuses_is_too_large() {
    let limit = Limit::policy_of(8);
    assert_eq!(
        of_error(DataDocument::Params, over_size(Some(12)), &limits()),
        Diagnostic::ParamsTooLarge { length: 12, limit }
    );
    assert_eq!(
        of_error(DataDocument::Params, over_size(None), &limits()),
        Diagnostic::ParamsTooLarge { length: 9, limit }
    );
    assert_eq!(
        of_error(DataDocument::Definitions, over_size(Some(9)), &limits()),
        Diagnostic::DefinitionsTooLarge {
            length: 9,
            limit: Limit::default_of(1_048_576)
        }
    );
}

/// `names` without the row of `limit`: what a docdefs with a limit more
/// than this crate knows looks like.
fn without(limit: docdefs::Limit) -> Vec<(docdefs::Limit, DataLimit)> {
    let names: Vec<_> = NAMES
        .iter()
        .copied()
        .filter(|(theirs, _)| *theirs != limit)
        .collect();
    assert_eq!(names.len(), NAMES.len() - 1);
    names
}

#[test]
fn a_limit_with_no_name_here_is_a_document_that_cannot_be_read() {
    let nodes = |document, names: &[(docdefs::Limit, DataLimit)]| {
        let over = Over {
            limit: docdefs::Limit::Nodes,
            given: None,
        };
        let place = Place::new(Some("a"), 3, 4);
        over_limit(document, over, place, "too many", &limits(), names)
    };
    assert_eq!(
        nodes(DataDocument::Params, &without(docdefs::Limit::Nodes)),
        Diagnostic::ParamsInvalid {
            key: Echo::new("a"),
            reason: DataReason::OverLimit,
            detail: Echo::new("too many"),
            line: OptionalNumber(Some(3)),
            column: OptionalNumber(Some(4)),
        }
    );
    assert_eq!(
        nodes(DataDocument::Definitions, &without(docdefs::Limit::Nodes)),
        Diagnostic::DefinitionsInvalid {
            key: Echo::new("a"),
            reason: DataReason::OverLimit,
            detail: Echo::new("too many"),
            line: OptionalNumber(Some(3)),
            column: OptionalNumber(Some(4)),
        }
    );
    assert_eq!(
        nodes(DataDocument::Params, &without(docdefs::Limit::Depth)),
        Diagnostic::ParamsLimitExceeded {
            key: Echo::new("a"),
            exceeded: DataLimit::Nodes,
            detail: Echo::new("too many"),
            needed: 4_000_001,
            limit: Limit {
                value: 4_000_000,
                source: LimitSource::Default
            },
            line: OptionalNumber(Some(3)),
            column: OptionalNumber(Some(4)),
        }
    );
}

#[test]
fn each_limit_has_the_name_docdefs_gives_it() {
    for (theirs, ours) in NAMES {
        assert_eq!(ours.to_string(), theirs.as_str());
    }
    let named: Vec<DataLimit> = NAMES.iter().map(|(_, ours)| *ours).collect();
    assert_eq!(named, DataLimit::ALL);
}

#[test]
fn the_highest_limit_needs_no_more_than_the_largest_number() {
    let most = DataLimits {
        max_params_bytes: Limit::policy_of(u64::MAX),
        ..DataLimits::default()
    };
    assert_eq!(
        of_error(DataDocument::Params, over_size(None), &most.in_force()),
        Diagnostic::ParamsTooLarge {
            length: u64::MAX,
            limit: Limit::policy_of(u64::MAX)
        }
    );
}
