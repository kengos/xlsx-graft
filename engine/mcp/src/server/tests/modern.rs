//! The requests of MCP 2026-07-28, which name their revision in
//! `params._meta`: each response compared as the whole line, and the requests
//! without that key, whose results get no `resultType`, `ttlMs` or `cacheScope`.

use super::{answer, cached, complete, meta, success, talk, version_result};
use serde_json::{Value, json};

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
            "instructions": "Before you work on a workbook, read the guide for the task with get_reference: xlsx-graft://reference/guide-reading to read one, xlsx-graft://reference/guide-verifying to verify one, xlsx-graft://reference/guide-writing to write one. This server has no tool that writes; guide-writing says how to write with the xlsx-graft CLI.",
        })))
    );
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

// The list of methods in `each_method_adds_or_omits_the_cache_keys` keeps in
// one place which methods get the cache keys. `initialize` and `ping` are not in
// that list: neither gets a result of MCP 2026-07-28 (`eras.rs`).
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
        (
            "skills/get",
            json!({ "uri": "skill://xlsx-graft/SKILL.md" }),
            true,
        ),
        (
            "resources/read",
            json!({ "uri": "skill://xlsx-graft/SKILL.md" }),
            true,
        ),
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
        json!({ "jsonrpc": "2.0", "id": id, "method": "resources/list", "params": params })
            .to_string()
    };
    let input = [
        request(1, json!({ "_meta": meta() })),
        request(2, json!({})),
    ]
    .join("\n");
    assert_eq!(
        talk(&input),
        [
            success(&cached(json!({ "resources": [] }))),
            json!({ "jsonrpc": "2.0", "id": 2, "result": { "resources": [] } }),
        ]
    );
}
