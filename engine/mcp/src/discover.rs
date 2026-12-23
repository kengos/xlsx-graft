//! The `server/discover` result (MCP 2026-07-28 server/discover): the
//! revisions, the capabilities, the instructions and this build's identity,
//! all fixed values.

use serde_json::{Value, json};

/// What the server tells a language model about using it.
const INSTRUCTIONS: &str = "Task procedures are the guide-* reference pages: guide-reading to read a workbook, guide-verifying to verify one, guide-writing to write one. Read a page with get_reference.";

/// The `server/discover` result, without `resultType`, `ttlMs` and
/// `cacheScope`, which `envelope::wrap` adds.
pub(crate) fn result() -> Value {
    json!({
        "supportedVersions": ["2026-07-28", "2025-11-25", "2025-06-18"],
        "capabilities": {
            "tools": {},
            "resources": {},
            "extensions": { "io.modelcontextprotocol/skills": {} },
        },
        "instructions": INSTRUCTIONS,
        "_meta": {
            "io.modelcontextprotocol/serverInfo": {
                "name": "xlsx-graft-mcp",
                "version": xlsx_graft_core::version(),
            },
        },
    })
}
