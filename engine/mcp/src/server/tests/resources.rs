//! `resources/read`: the skill's `SKILL.md` and the reference pages, the
//! errors for a `uri` that names no resource and for a request without a
//! string `uri`, and the empty lists of resources and templates.

use super::{answer, cached, failure, meta, success, talk};
use serde_json::{Value, json};

/// The `SKILL.md` file the server embeds.
const SKILL: &str = include_str!("../../../../reference/skills/xlsx-graft/SKILL.md");

/// The response line of `resources/read` for `uri` without a revision, and the
/// one for a 2026-07-28 request.
fn read(uri: &str) -> (Value, Value) {
    (
        answer("resources/read", &json!({ "uri": uri })),
        answer("resources/read", &json!({ "_meta": meta(), "uri": uri })),
    )
}

/// The response line for a request without a revision and the one for a
/// 2026-07-28 request, each with `content` as the one element of
/// `result.contents`.
fn contents(content: Value) -> (Value, Value) {
    let result = json!({ "contents": [content] });
    (success(&result), success(&cached(result)))
}

#[test]
fn the_skill_file_is_read_by_its_uri() {
    assert_eq!(
        read("skill://xlsx-graft/SKILL.md"),
        contents(json!({
            "uri": "skill://xlsx-graft/SKILL.md",
            "mimeType": "text/markdown",
            "text": SKILL,
        }))
    );
}

#[test]
fn each_reference_page_is_read_with_the_text_get_reference_returns() {
    let list = answer("tools/call", &json!({ "name": "list_reference" }));
    let pages = list["result"]["structuredContent"]["pages"]
        .as_array()
        .unwrap();
    assert!(!pages.is_empty());
    for page in pages {
        let uri = page["uri"].as_str().unwrap();
        let got = answer(
            "tools/call",
            &json!({ "name": "get_reference", "arguments": { "uri": uri } }),
        );
        assert_eq!(
            read(uri),
            contents(json!({
                "uri": uri,
                "mimeType": page["mimeType"],
                "text": got["result"]["content"][0]["text"],
            })),
            "{uri}"
        );
    }
}

/// Compares only `mimeType`:
/// `each_reference_page_is_read_with_the_text_get_reference_returns` compares
/// the whole response line of every page, and this test fixes the literal
/// `application/schema+json`.
#[test]
fn a_json_schema_page_is_read_as_a_schema() {
    let (legacy, _) = read("xlsx-graft://reference/write-ops-schema");
    assert_eq!(
        legacy["result"]["contents"][0]["mimeType"],
        "application/schema+json"
    );
}

#[test]
fn a_uri_that_names_no_resource_is_resource_not_found() {
    let long = format!("xlsx-graft://reference/{}", "a".repeat(10_000));
    for uri in [
        "xlsx-graft://reference/no-such-page",
        "skill://xlsx-graft/nope.md",
        "file:///etc/passwd",
        long.as_str(),
    ] {
        assert_eq!(
            read(uri),
            (
                failure(-32002, "resource not found"),
                failure(-32602, "resource not found"),
            ),
            "{uri}"
        );
    }
}

#[test]
fn a_read_without_a_string_uri_is_invalid_params() {
    let expected = failure(-32602, "resources/read needs a string `uri`");
    for params in [
        Value::Null,
        json!({}),
        json!({ "uri": 1 }),
        json!({ "_meta": meta() }),
        json!({ "_meta": meta(), "uri": 1 }),
    ] {
        assert_eq!(answer("resources/read", &params), expected, "{params}");
    }
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/read" });
    assert_eq!(talk(&request.to_string()), [expected]);
}

#[test]
fn the_resource_lists_are_empty() {
    for (method, result) in [
        ("resources/list", json!({ "resources": [] })),
        (
            "resources/templates/list",
            json!({ "resourceTemplates": [] }),
        ),
    ] {
        assert_eq!(answer(method, &json!({})), success(&result), "{method}");
        assert_eq!(
            answer(method, &json!({ "_meta": meta() })),
            success(&cached(result)),
            "{method}"
        );
    }
}
