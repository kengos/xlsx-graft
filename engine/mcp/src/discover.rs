//! The `server/discover` result (MCP 2026-07-28 server/discover): the
//! revisions, the capabilities and the instructions.

use crate::era::SUPPORTED_VERSIONS;
use serde_json::{Value, json};

/// What the server tells a language model about using it.
pub(crate) const INSTRUCTIONS: &str = "Before you work on a workbook, read the guide for the task with get_reference: xlsx-graft://reference/guide-reading to read one, xlsx-graft://reference/guide-verifying to verify one, xlsx-graft://reference/guide-writing to write one. This server has no tool that writes; guide-writing says how to write with the xlsx-graft CLI.";

/// The name of the skills extension in a `capabilities.extensions`.
pub(crate) const SKILLS_EXTENSION: &str = "io.modelcontextprotocol/skills";

/// The `server/discover` result, without `resultType`, `_meta`, `ttlMs` and
/// `cacheScope`, which `envelope::wrap` adds.
pub(crate) fn result() -> Value {
    json!({
        "supportedVersions": SUPPORTED_VERSIONS,
        "capabilities": {
            "tools": {},
            "resources": {},
            "extensions": { SKILLS_EXTENSION: {} },
        },
        "instructions": INSTRUCTIONS,
    })
}
