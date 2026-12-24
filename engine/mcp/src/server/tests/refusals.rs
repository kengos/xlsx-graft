//! The errors of a request without a revision and of a 2026-07-28 request:
//! those that differ between the two (a resource that does not exist, the
//! `arguments` of a tool that do not match its schema) and those that are the
//! same.

use super::{answer, complete, failure, meta, success};
use serde_json::{Value, json};

/// The `tools/call` calls whose `arguments` the tool refuses, each with the
/// message that says why.
fn refused_arguments() -> [(&'static str, Value, &'static str); 5] {
    [
        (
            "describe_sheet",
            json!({ "path": "a.xlsx", "maxRows": 0 }),
            "maxRows 0 is not between 1 and 10000",
        ),
        (
            "describe_sheet",
            json!({ "path": 1 }),
            "describe_sheet needs a string `path`",
        ),
        (
            "tree",
            json!({ "path": "a.xlsx", "depth": 1 }),
            "tree takes path, not depth",
        ),
        (
            "get_reference",
            json!({}),
            "get_reference needs a string `uri`",
        ),
        ("verify", json!(3), "verify needs a string `path`"),
    ]
}

#[test]
fn a_resource_that_does_not_exist_is_resource_not_found_without_a_revision() {
    let params = json!({ "uri": "xlsx-graft://reference/no-such-page" });
    assert_eq!(
        answer("resources/read", &params),
        failure(-32002, "resource not found")
    );
}

#[test]
fn a_resource_that_does_not_exist_is_invalid_params_for_a_2026_07_28_request() {
    let params = json!({ "_meta": meta(), "uri": "xlsx-graft://reference/no-such-page" });
    assert_eq!(
        answer("resources/read", &params),
        failure(-32602, "resource not found")
    );
}

#[test]
fn refused_tool_arguments_are_invalid_params_without_a_revision() {
    for (name, arguments, message) in refused_arguments() {
        let params = json!({ "name": name, "arguments": arguments });
        assert_eq!(
            answer("tools/call", &params),
            failure(-32602, message),
            "{params}"
        );
    }
}

#[test]
fn refused_tool_arguments_are_a_tool_error_for_a_2026_07_28_request() {
    for (name, arguments, message) in refused_arguments() {
        let params = json!({ "_meta": meta(), "name": name, "arguments": arguments });
        assert_eq!(
            answer("tools/call", &params),
            success(&complete(json!({
                "content": [{ "type": "text", "text": message }],
                "isError": true,
            }))),
            "{params}"
        );
    }
}

#[test]
fn an_error_that_names_no_tool_or_skill_is_the_same_with_and_without_a_revision() {
    for (method, params, message) in [
        (
            "tools/call",
            json!({ "name": "nope" }),
            "unknown tool: nope",
        ),
        ("tools/call", json!({}), "tools/call needs a string `name`"),
        (
            "skills/get",
            json!({ "uri": "skill://nope/SKILL.md" }),
            "skill not found",
        ),
    ] {
        let mut modern = params.clone();
        modern["_meta"] = meta();
        for params in [params, modern] {
            assert_eq!(
                answer(method, &params),
                failure(-32602, message),
                "{params}"
            );
        }
    }
}
