//! The `initialize` handshake: the revision agreement, and the result that
//! names the capabilities and this build.

use serde_json::{Value, json};

/// The MCP revision this server speaks, and answers with when the client
/// asks for one it does not know.
const PROTOCOL_VERSION: &str = "2025-06-18";

/// Every revision this server accepts. A revision is added only after its
/// changelog has been read against `serve`'s loop: 2025-03-26, for one,
/// requires a server to accept JSON-RPC batches, which the loop answers with
/// INVALID_REQUEST (batching was removed in 2025-06-18), and has no
/// `structuredContent`, which every tool that declares an `outputSchema`
/// answers with.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &[PROTOCOL_VERSION];

/// The `initialize` result: the agreed revision, the capabilities (tools
/// only) and this build's identity.
pub(crate) fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    json!({
        "protocolVersion": negotiate_version(requested),
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "xlsx-graft-mcp", "version": xlsx_graft_core::version() },
    })
}

/// Echoes a requested revision this server accepts; anything else, or none,
/// gets [`PROTOCOL_VERSION`], and the client decides whether to go on.
fn negotiate_version(requested: Option<&str>) -> &'static str {
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|v| Some(*v) == requested)
        .unwrap_or(PROTOCOL_VERSION)
}
