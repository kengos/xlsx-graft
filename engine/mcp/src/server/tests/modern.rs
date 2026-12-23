//! The requests of MCP 2026-07-28, which name their revision in
//! `params._meta`: each response compared as the whole line, and the requests
//! without that key, whose results get no `resultType`, `ttlMs` or `cacheScope`.

use super::{answer, complete, meta, success, talk, version_result};
use serde_json::{Value, json};

/// `result` as sent for a 2026-07-28 request when the result may be cached.
fn cached(result: Value) -> Value {
    let mut result = complete(result);
    result["ttlMs"] = json!(3_600_000);
    result["cacheScope"] = json!("public");
    result
}

#[test]
fn server_discover_names_the_revisions_capabilities_and_server() {
    assert_eq!(
        answer("server/discover", &json!({ "_meta": meta() })),
        success(&cached(json!({
            "supportedVersions": ["2026-07-28", "2025-11-25", "2025-06-18"],
            "capabilities": {
                "tools": {},
                "resources": {},
                "extensions": { "io.modelcontextprotocol/skills": {} },
            },
            "instructions": "Task procedures are the guide-* reference pages: guide-reading to read a workbook, guide-verifying to verify one, guide-writing to write one. Read a page with get_reference.",
        })))
    );
}

#[test]
fn the_list_methods_answer_empty_lists_that_may_be_cached() {
    for (method, result) in [
        ("skills/list", json!({ "skills": [] })),
        ("resources/list", json!({ "resources": [] })),
        (
            "resources/templates/list",
            json!({ "resourceTemplates": [] }),
        ),
    ] {
        assert_eq!(
            answer(method, &json!({ "_meta": meta() })),
            success(&cached(result)),
            "{method}"
        );
    }
}

#[test]
fn tools_list_adds_the_result_type_the_server_and_the_cache_keys() {
    let legacy = answer("tools/list", &json!({}));
    assert_eq!(
        answer("tools/list", &json!({ "_meta": meta() })),
        success(&cached(json!({ "tools": legacy["result"]["tools"] })))
    );
}

#[test]
fn tools_call_adds_the_result_type_and_the_server_and_no_cache_keys() {
    assert_eq!(
        answer("tools/call", &json!({ "_meta": meta(), "name": "version" })),
        success(&complete(version_result()))
    );
}

// `resources/read` and `skills/get` are not in this test's list of methods: each
// answers every request with an error (resources.rs, skills.rs), and an error
// response has no `result`. `refusals.rs` compares each of these responses as
// the whole line; this list keeps in one place which methods get the cache
// keys. `initialize` and `ping` are not in the list either: neither gets a
// result of MCP 2026-07-28 (`eras.rs`).
#[test]
fn each_method_adds_or_omits_the_cache_keys() {
    let server = json!({
        "io.modelcontextprotocol/serverInfo": {
            "name": "xlsx-graft-mcp",
            "version": xlsx_graft_core::version(),
        },
    });
    for (method, mut params, cacheable) in [
        ("tools/call", json!({ "name": "version" }), false),
        ("tools/list", json!({}), true),
        ("server/discover", json!({}), true),
        ("resources/list", json!({}), true),
        ("resources/templates/list", json!({}), true),
        ("skills/list", json!({}), true),
    ] {
        params["_meta"] = meta();
        let response = answer(method, &params);
        let result = &response["result"];
        assert_eq!(
            (
                result.get("resultType"),
                result.get("_meta"),
                result.get("ttlMs"),
                result.get("cacheScope"),
            ),
            (
                Some(&json!("complete")),
                Some(&server),
                cacheable.then(|| json!(3_600_000)).as_ref(),
                cacheable.then(|| json!("public")).as_ref(),
            ),
            "{method}"
        );
    }
}

#[test]
fn requests_of_both_kinds_in_one_session_are_each_answered_in_their_own_form() {
    let request = |id: u32, params: Value| {
        json!({ "jsonrpc": "2.0", "id": id, "method": "skills/list", "params": params }).to_string()
    };
    let input = [
        request(1, json!({ "_meta": meta() })),
        request(2, json!({})),
    ]
    .join("\n");
    assert_eq!(
        talk(&input),
        [
            success(&cached(json!({ "skills": [] }))),
            json!({ "jsonrpc": "2.0", "id": 2, "result": { "skills": [] } }),
        ]
    );
}
