//! The requests of MCP 2026-07-28, which name their revision in
//! `params._meta`: each response compared as the whole line, and the requests
//! without that key, whose results get no `resultType`, `ttlMs` or `cacheScope`.

use super::talk;
use serde_json::{Value, json};
use xlsx_graft_core::version;

/// The `_meta` of a 2026-07-28 request.
fn meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    })
}

/// The line of a request with id 1.
fn request(method: &str, params: &Value) -> String {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string()
}

/// The response line that carries `result`.
fn success(result: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "result": result })
}

/// The response line of the -32602 error with `message`.
fn invalid_params(message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32602, "message": message } })
}

/// The one response to a request.
fn answer(method: &str, params: &Value) -> Value {
    let mut responses = talk(&request(method, params));
    assert_eq!(responses.len(), 1);
    responses.remove(0)
}

/// The result of the `version` tool, without `resultType`, which a request
/// that names its revision gets.
fn version_result() -> Value {
    json!({
        "content": [{ "type": "text", "text": format!(r#"{{"version":"{}"}}"#, version()) }],
        "structuredContent": { "version": version() },
        "isError": false,
    })
}

#[test]
fn server_discover_names_the_revisions_capabilities_and_server() {
    assert_eq!(
        answer("server/discover", &json!({ "_meta": meta() })),
        success(&json!({
            "resultType": "complete",
            "supportedVersions": ["2026-07-28", "2025-11-25", "2025-06-18"],
            "capabilities": {
                "tools": {},
                "resources": {},
                "extensions": { "io.modelcontextprotocol/skills": {} },
            },
            "instructions": "Task procedures are the guide-* reference pages: guide-reading to read a workbook, guide-verifying to verify one, guide-writing to write one. Read a page with get_reference.",
            "ttlMs": 3_600_000,
            "cacheScope": "public",
            "_meta": {
                "io.modelcontextprotocol/serverInfo": {
                    "name": "xlsx-graft-mcp",
                    "version": version(),
                },
            },
        }))
    );
}

#[test]
fn the_list_methods_answer_empty_lists_that_may_be_cached() {
    for (method, key) in [
        ("skills/list", "skills"),
        ("resources/list", "resources"),
        ("resources/templates/list", "resourceTemplates"),
    ] {
        let mut result = json!({
            "resultType": "complete",
            "ttlMs": 3_600_000,
            "cacheScope": "public",
        });
        result[key] = json!([]);
        assert_eq!(
            answer(method, &json!({ "_meta": meta() })),
            success(&result),
            "{method}"
        );
    }
}

#[test]
fn skills_get_finds_no_skill() {
    let params = json!({ "_meta": meta(), "uri": "skill://xlsx-graft/SKILL.md" });
    assert_eq!(
        answer("skills/get", &params),
        invalid_params("skill not found")
    );
}

#[test]
fn resources_read_finds_no_resource() {
    let params = json!({ "_meta": meta(), "uri": "xlsx-graft://reference/reference" });
    assert_eq!(
        answer("resources/read", &params),
        invalid_params("resource not found")
    );
}

#[test]
fn tools_list_adds_the_result_type_and_the_cache_keys() {
    let input = [
        request("tools/list", &json!({})),
        request("tools/list", &json!({ "_meta": meta() })),
    ]
    .join("\n");
    let responses = talk(&input);
    assert_eq!(responses.len(), 2);
    assert_eq!(
        responses[1],
        success(&json!({
            "resultType": "complete",
            "tools": responses[0]["result"]["tools"],
            "ttlMs": 3_600_000,
            "cacheScope": "public",
        }))
    );
}

#[test]
fn tools_call_adds_the_result_type_and_no_cache_keys() {
    let mut result = version_result();
    result["resultType"] = json!("complete");
    assert_eq!(
        answer("tools/call", &json!({ "_meta": meta(), "name": "version" })),
        success(&result)
    );
}

#[test]
fn ping_adds_the_result_type_and_no_cache_keys() {
    assert_eq!(
        answer("ping", &json!({ "_meta": meta() })),
        success(&json!({ "resultType": "complete" }))
    );
}

#[test]
fn initialize_adds_the_result_type_and_no_cache_keys() {
    let params = json!({ "_meta": meta(), "protocolVersion": "2025-06-18" });
    assert_eq!(
        answer("initialize", &params),
        success(&json!({
            "resultType": "complete",
            "protocolVersion": "2025-06-18",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "xlsx-graft-mcp", "version": version() },
        }))
    );
}

// `resources/read` and `skills/get` are not in this test's list of methods: each
// answers every request with the -32602 error (resources.rs, skills.rs), and an
// error response has no `result`. The tests above compare each of these
// responses as the whole line; this list keeps in one place which methods get
// the cache keys.
#[test]
fn each_method_adds_or_omits_the_cache_keys() {
    for (method, mut params, cached) in [
        ("initialize", json!({}), false),
        ("ping", json!({}), false),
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
                result.get("ttlMs"),
                result.get("cacheScope"),
            ),
            (
                Some(&json!("complete")),
                cached.then(|| json!(3_600_000)).as_ref(),
                cached.then(|| json!("public")).as_ref(),
            ),
            "{method}"
        );
    }
}

#[test]
fn a_list_method_without_meta_adds_no_keys() {
    for (method, result) in [
        ("skills/list", json!({ "skills": [] })),
        ("resources/list", json!({ "resources": [] })),
        (
            "resources/templates/list",
            json!({ "resourceTemplates": [] }),
        ),
    ] {
        assert_eq!(answer(method, &json!({})), success(&result), "{method}");
    }
}

#[test]
fn a_meta_without_the_revision_key_gets_no_result_type() {
    let params = json!({ "_meta": { "progressToken": 1 }, "name": "version" });
    assert_eq!(answer("tools/call", &params), success(&version_result()));
}
