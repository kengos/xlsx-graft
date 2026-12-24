//! Which revision a request is answered as, from its method and
//! `params._meta`: a request without a revision, a request of MCP
//! 2026-07-28, or an error.

use super::{answer, failure, meta, success, version_result};
use serde_json::{Value, json};
use xlsx_graft_core::version;

/// The response line of the -32022 error for the revision `requested`.
fn unsupported(requested: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "error": {
            "code": -32022,
            "message": "Unsupported protocol version",
            "data": {
                "supported": ["2026-07-28", "2025-11-25", "2025-06-18"],
                "requested": requested,
            },
        },
    })
}

/// The `_meta` that names `version` as the revision, with the client's
/// capabilities.
fn meta_of(version: &Value) -> Value {
    let mut meta = meta();
    meta["io.modelcontextprotocol/protocolVersion"] = version.clone();
    meta
}

#[test]
fn initialize_with_a_revision_in_meta_is_answered_as_a_request_without_a_revision() {
    for meta in [meta(), meta_of(&json!("1999-01-01")), meta_of(&json!(1))] {
        let params = json!({ "_meta": meta, "protocolVersion": "2025-06-18" });
        assert_eq!(
            answer("initialize", &params),
            success(&json!({
                "protocolVersion": "2025-06-18",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "xlsx-graft-mcp", "version": version() },
                "instructions": "Before you work on a workbook, read the guide for the task with get_reference: xlsx-graft://reference/guide-reading to read one, xlsx-graft://reference/guide-verifying to verify one, xlsx-graft://reference/guide-writing to write one. This server has no tool that writes; guide-writing says how to write with the xlsx-graft CLI.",
            })),
            "{meta}"
        );
    }
}

#[test]
fn a_request_without_the_revision_key_gets_a_result_without_added_keys() {
    for params in [
        json!({ "name": "version" }),
        json!({ "name": "version", "_meta": {} }),
        json!({ "name": "version", "_meta": 3 }),
        json!({ "name": "version", "_meta": { "progressToken": 1 } }),
        json!({ "name": "version", "_meta": { "io.modelcontextprotocol/clientCapabilities": {} } }),
    ] {
        assert_eq!(
            answer("tools/call", &params),
            success(&version_result()),
            "{params}"
        );
    }
    assert_eq!(answer("ping", &Value::Null), success(&json!({})));
    assert_eq!(
        answer("resources/list", &json!({})),
        success(&json!({ "resources": [] }))
    );
}

#[test]
fn server_discover_without_the_revision_key_is_invalid_params() {
    for params in [
        Value::Null,
        json!({}),
        json!({ "_meta": { "progressToken": 1 } }),
    ] {
        assert_eq!(
            answer("server/discover", &params),
            failure(
                -32602,
                "server/discover needs io.modelcontextprotocol/protocolVersion in params._meta"
            ),
            "{params}"
        );
    }
}

#[test]
fn a_revision_that_is_not_a_string_is_invalid_params() {
    for version in [json!(1), json!(null), json!({ "v": "2026-07-28" })] {
        let params = json!({ "_meta": meta_of(&version) });
        assert_eq!(
            answer("tools/list", &params),
            failure(
                -32602,
                "io.modelcontextprotocol/protocolVersion must be a string"
            ),
            "{version}"
        );
    }
}

#[test]
fn a_revision_in_meta_other_than_2026_07_28_is_unsupported() {
    let long = format!("2\u{7}{}", "x".repeat(300));
    for (version, requested) in [
        ("2027-01-01", "2027-01-01".to_owned()),
        ("2025-11-25", "2025-11-25".to_owned()),
        (long.as_str(), format!("2{}", "x".repeat(199))),
    ] {
        let params = json!({ "_meta": meta_of(&json!(version)) });
        assert_eq!(
            answer("tools/list", &params),
            unsupported(&requested),
            "{version}"
        );
    }
}

#[test]
fn a_2026_07_28_request_without_an_object_of_client_capabilities_is_invalid_params() {
    let version = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28" });
    let mut null = meta();
    null["io.modelcontextprotocol/clientCapabilities"] = Value::Null;
    let mut string = meta();
    string["io.modelcontextprotocol/clientCapabilities"] = json!("tools");
    for meta in [version, null, string] {
        assert_eq!(
            answer("tools/list", &json!({ "_meta": meta })),
            failure(
                -32602,
                "params._meta needs an object io.modelcontextprotocol/clientCapabilities"
            ),
            "{meta}"
        );
    }
}

#[test]
fn the_revision_is_checked_before_the_client_capabilities_and_the_method() {
    let without_capabilities =
        |version: &str| json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": version } });
    assert_eq!(
        answer("tools/list", &without_capabilities("2027-01-01")),
        unsupported("2027-01-01")
    );
    assert_eq!(
        answer("ping", &json!({ "_meta": meta_of(&json!("2027-01-01")) })),
        unsupported("2027-01-01")
    );
    assert_eq!(
        answer("ping", &without_capabilities("2026-07-28")),
        failure(
            -32602,
            "params._meta needs an object io.modelcontextprotocol/clientCapabilities"
        )
    );
}

#[test]
fn a_2026_07_28_ping_or_unknown_method_is_method_not_found() {
    for method in ["ping", "prompts/list"] {
        assert_eq!(
            answer(method, &json!({ "_meta": meta() })),
            failure(-32601, &format!("unknown method: {method}"))
        );
    }
}
