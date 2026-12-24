//! The initialize handshake, the revision agreement, notifications and
//! ping, and the tool methods reached through the loop.

use super::{PING, talk};
use serde_json::{Value, json};
use xlsx_graft_core::version;

fn initialize_with(params: &str) -> Value {
    let request = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"initialize"{params}}}"#);
    let mut responses = talk(&request);
    assert_eq!(responses.len(), 1);
    responses.remove(0)
}

/// The response line of `initialize` that agrees `revision` and offers
/// `capabilities`.
fn initialized(revision: &str, capabilities: &Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": revision,
            "capabilities": capabilities,
            "serverInfo": { "name": "xlsx-graft-mcp", "version": version() },
            "instructions": "Before you work on a workbook, read the guide for the task with get_reference: xlsx-graft://reference/guide-reading to read one, xlsx-graft://reference/guide-verifying to verify one, xlsx-graft://reference/guide-writing to write one. This server has no tool that writes; guide-writing says how to write with the xlsx-graft CLI.",
        },
    })
}

#[test]
fn initialize_agrees_each_accepted_revision_and_names_the_server() {
    for revision in ["2025-06-18", "2025-11-25"] {
        let response = initialize_with(&format!(
            r#","params":{{"protocolVersion":"{revision}","capabilities":{{}},"clientInfo":{{"name":"t","version":"0"}}}}"#
        ));
        assert_eq!(response, initialized(revision, &json!({ "tools": {} })));
    }
}

#[test]
fn an_unknown_or_missing_revision_gets_the_latest_one_initialize_accepts() {
    // 2025-03-26 is not accepted: it requires JSON-RPC batches. 2026-07-28
    // has no `initialize`.
    for params in [
        r#","params":{"protocolVersion":"2025-03-26"}"#,
        r#","params":{"protocolVersion":"1999-01-01"}"#,
        r#","params":{"protocolVersion":"2026-07-28"}"#,
        r#","params":{"protocolVersion":7}"#,
        r#","params":{}"#,
        "",
    ] {
        assert_eq!(
            initialize_with(params),
            initialized("2025-11-25", &json!({ "tools": {} })),
            "{params}"
        );
    }
}

#[test]
fn a_client_that_names_the_skills_extension_is_offered_it_with_resources() {
    for settings in [json!({}), json!(true)] {
        let params = json!({
            "protocolVersion": "2025-11-25",
            "capabilities": { "extensions": { "io.modelcontextprotocol/skills": settings } },
        });
        assert_eq!(
            initialize_with(&format!(r#","params":{params}"#)),
            initialized(
                "2025-11-25",
                &json!({
                    "tools": {},
                    "resources": {},
                    "extensions": { "io.modelcontextprotocol/skills": {} },
                })
            ),
            "{params}"
        );
    }
}

#[test]
fn a_client_that_does_not_name_the_skills_extension_is_offered_tools_only() {
    for extensions in [
        json!({}),
        json!({ "io.modelcontextprotocol/tasks": {} }),
        json!(["io.modelcontextprotocol/skills"]),
        json!("io.modelcontextprotocol/skills"),
    ] {
        let params = json!({
            "protocolVersion": "2025-11-25",
            "capabilities": { "extensions": extensions },
        });
        assert_eq!(
            initialize_with(&format!(r#","params":{params}"#)),
            initialized("2025-11-25", &json!({ "tools": {} })),
            "{params}"
        );
    }
}

#[test]
fn notifications_are_never_answered_and_the_session_goes_on() {
    let input = [
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#,
        r#"{"jsonrpc":"2.0","method":"tools/call","params":{"name":"nope"}}"#,
        PING,
    ]
    .join("\n");
    let responses = talk(&input);
    assert_eq!(
        responses,
        [json!({ "jsonrpc": "2.0", "id": 9, "result": {} })]
    );
}

#[test]
fn string_and_integer_ids_are_echoed_back() {
    for id in [json!("abc"), json!(0), json!(-7), json!(u64::MAX)] {
        let request = json!({ "jsonrpc": "2.0", "id": id, "method": "ping" }).to_string();
        assert_eq!(
            talk(&request),
            [json!({ "jsonrpc": "2.0", "id": id, "result": {} })]
        );
    }
}

#[test]
fn the_tool_methods_answer_through_the_loop() {
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"version"}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nope"}}"#,
    ]
    .join("\n");
    let responses = talk(&input);
    assert_eq!(responses.len(), 3);
    assert_eq!(responses[0]["result"]["tools"][0]["name"], "version");
    assert_eq!(
        responses[1]["result"]["structuredContent"],
        json!({ "version": version() })
    );
    assert_eq!(
        responses[2]["error"],
        json!({ "code": -32602, "message": "unknown tool: nope" })
    );
}
