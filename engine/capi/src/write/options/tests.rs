//! Unit tests for the options of a write handle.

use super::policy;
use crate::status::XLSX_GRAFT_ERR_INVALID_ARG;
use serde_json::json;

#[test]
fn options_that_give_no_policy_are_none() {
    for options in ["", " \n", "null", "{}", r#"{"policy":null}"#] {
        assert_eq!(policy(options.as_bytes()), Ok(None), "{options:?}");
    }
}

#[test]
fn the_policy_is_the_value_of_the_key() {
    assert_eq!(
        policy(br#"{"policy":{"maxEntryBytes":5}}"#),
        Ok(Some(json!({"maxEntryBytes": 5})))
    );
    // A policy that is not an object is a fault of the policy, not of the
    // options: the session reports it.
    assert_eq!(policy(br#"{"policy":7}"#), Ok(Some(json!(7))));
}

#[test]
fn options_that_are_not_an_object_of_the_key_policy_are_invalid() {
    let too_large = format!(r#"{{"policy":"{}"}}"#, "x".repeat(2 << 20));
    let exact = " ".repeat(2 << 20);
    assert_eq!(policy(exact.as_bytes()), Ok(None));
    for options in [
        "[]",
        "1",
        "\"x\"",
        "not json",
        r#"{"rules":{}}"#,
        r#"{"policy":{},"rules":{}}"#,
        &too_large,
    ] {
        assert_eq!(
            policy(options.as_bytes()),
            Err(XLSX_GRAFT_ERR_INVALID_ARG),
            "{:.30}",
            options
        );
    }
    let one_over = " ".repeat((2 << 20) + 1);
    assert_eq!(policy(one_over.as_bytes()), Err(XLSX_GRAFT_ERR_INVALID_ARG));
}
