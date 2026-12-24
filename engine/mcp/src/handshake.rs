//! The `initialize` handshake: the revision agreement, and the result that
//! names the capabilities, the instructions and this build.

use crate::discover::{INSTRUCTIONS, SKILLS_EXTENSION};
use crate::era::LEGACY_VERSIONS;
use serde_json::{Value, json};

/// The `initialize` result: the agreed revision, the capabilities, the
/// instructions and this build's identity.
///
/// The capabilities are tools only, unless the client names the skills
/// extension in its `capabilities.extensions`: then `resources` and the
/// extension are offered too.
pub(crate) fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let names_skills = params
        .get("capabilities")
        .and_then(|capabilities| capabilities.get("extensions"))
        .and_then(|extensions| extensions.get(SKILLS_EXTENSION))
        .is_some();
    let capabilities = if names_skills {
        json!({
            "tools": {},
            "resources": {},
            "extensions": { SKILLS_EXTENSION: {} },
        })
    } else {
        json!({ "tools": {} })
    };
    json!({
        "protocolVersion": negotiate_version(requested),
        "capabilities": capabilities,
        "serverInfo": { "name": "xlsx-graft-mcp", "version": xlsx_graft_core::version() },
        "instructions": INSTRUCTIONS,
    })
}

/// Echoes a requested revision of [`LEGACY_VERSIONS`]; anything else, or
/// none, gets the first of them, and the client decides whether to go on.
fn negotiate_version(requested: Option<&str>) -> &'static str {
    let [latest, _] = LEGACY_VERSIONS;
    LEGACY_VERSIONS
        .into_iter()
        .find(|version| Some(*version) == requested)
        .unwrap_or(latest)
}
