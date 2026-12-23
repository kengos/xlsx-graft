//! Which of the two kinds of MCP request a request is: one that names its
//! revision in `params._meta` (MCP 2026-07-28), or one that does not.

use crate::rpc::RpcError;
use serde_json::Value;

/// The key of `params._meta` that names the revision of a request.
const PROTOCOL_VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";

/// The kind of a request.
pub(crate) enum Era {
    /// No revision in `params._meta`: a request of a session that starts
    /// with `initialize`.
    Legacy,
    /// The request names its revision, as MCP 2026-07-28 does.
    Modern,
}

/// The kind of the request whose `params` these are. Only the presence of
/// the revision key is looked at, not its value and not the method, so this
/// never returns `Err`.
pub(crate) fn of(_method: &str, params: &Value) -> Result<Era, RpcError> {
    let revision = params
        .get("_meta")
        .and_then(|meta| meta.get(PROTOCOL_VERSION_KEY));
    Ok(match revision {
        Some(_) => Era::Modern,
        None => Era::Legacy,
    })
}
