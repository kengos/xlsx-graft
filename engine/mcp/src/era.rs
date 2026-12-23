//! Which revision a request is answered as: a request that names no revision
//! in `params._meta` (a session that starts with `initialize`), a request of
//! MCP 2026-07-28, or one that is refused because of its method and
//! `params._meta`.

use crate::rpc::{INVALID_PARAMS, METHOD_NOT_FOUND, RpcError, UNSUPPORTED_PROTOCOL_VERSION, clip};
use serde_json::{Value, json};

/// The key of `params._meta` that names the revision of a request.
const PROTOCOL_VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";

/// The key of `params._meta` that holds the client's capabilities.
const CLIENT_CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";

/// The revisions a request may name in `params._meta`.
pub(crate) const MODERN_VERSIONS: [&str; 1] = ["2026-07-28"];

/// The revisions `initialize` accepts; the first one is the answer to a
/// client that asks for any other. A revision is added only after its
/// changelog has been read against `serve`'s loop: 2025-03-26, for one,
/// requires a server to accept JSON-RPC batches, which the loop answers with
/// INVALID_REQUEST (batching was removed in 2025-06-18), and has no
/// `structuredContent`, which every tool that declares an `outputSchema`
/// answers with.
pub(crate) const LEGACY_VERSIONS: [&str; 2] = ["2025-11-25", "2025-06-18"];

/// Every revision the server speaks: [`MODERN_VERSIONS`], then
/// [`LEGACY_VERSIONS`].
pub(crate) const SUPPORTED_VERSIONS: [&str; 3] =
    [MODERN_VERSIONS[0], LEGACY_VERSIONS[0], LEGACY_VERSIONS[1]];

/// The kind of a request.
pub(crate) enum Era {
    /// A request of a session that starts with `initialize`, `initialize`
    /// included.
    Legacy,
    /// The request names a revision of [`MODERN_VERSIONS`] in `params._meta`.
    Modern,
}

/// The kind of the request of `method` with `params`.
///
/// `initialize` is `Legacy` whatever its `params._meta` holds (MCP
/// 2026-07-28 basic/lifecycle). Any other request without the revision key in
/// `params._meta` is `Legacy`, except `server/discover`, which is an error.
///
/// # Errors
///
/// `INVALID_PARAMS` for `server/discover` without the revision key, for a
/// revision that is not a string and for a `Modern` request without an object
/// of client capabilities; `UNSUPPORTED_PROTOCOL_VERSION` for a revision that
/// is not in [`MODERN_VERSIONS`]; `METHOD_NOT_FOUND` for a `Modern` `ping`,
/// which MCP 2026-07-28 does not have.
pub(crate) fn of(method: &str, params: &Value) -> Result<Era, RpcError> {
    if method == "initialize" {
        return Ok(Era::Legacy);
    }
    let meta = params.get("_meta");
    let Some(version) = meta.and_then(|meta| meta.get(PROTOCOL_VERSION_KEY)) else {
        if method == "server/discover" {
            return Err(RpcError::new(
                INVALID_PARAMS,
                format!("server/discover needs {PROTOCOL_VERSION_KEY} in params._meta"),
            ));
        }
        return Ok(Era::Legacy);
    };
    let Some(version) = version.as_str() else {
        return Err(RpcError::new(
            INVALID_PARAMS,
            format!("{PROTOCOL_VERSION_KEY} must be a string"),
        ));
    };
    if !MODERN_VERSIONS.contains(&version) {
        return Err(RpcError::with_data(
            UNSUPPORTED_PROTOCOL_VERSION,
            "Unsupported protocol version",
            json!({ "supported": SUPPORTED_VERSIONS, "requested": clip(version) }),
        ));
    }
    let capabilities = meta.and_then(|meta| meta.get(CLIENT_CAPABILITIES_KEY));
    if !capabilities.is_some_and(Value::is_object) {
        return Err(RpcError::new(
            INVALID_PARAMS,
            format!("params._meta needs an object {CLIENT_CAPABILITIES_KEY}"),
        ));
    }
    if method == "ping" {
        return Err(RpcError::new(METHOD_NOT_FOUND, "unknown method: ping"));
    }
    Ok(Era::Modern)
}
