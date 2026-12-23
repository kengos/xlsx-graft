//! The response that is sent for a method's outcome, by the revision of the
//! request: the keys a result of MCP 2026-07-28 carries beyond its body, and
//! the errors that differ between a request without a revision in
//! `params._meta` and a 2026-07-28 request.

use crate::era::Era;
use crate::methods::{Answer, Refusal};
use crate::rpc::{INVALID_PARAMS, RESOURCE_NOT_FOUND, RpcError};
use serde_json::{Value, json};

/// How long a client may keep a cacheable result, in milliseconds (one
/// hour): what a cacheable result says changes only with the build.
const TTL_MS: u64 = 3_600_000;

/// The key of a result's `_meta` that holds this build's identity.
const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";

/// The message of the error for a `resources/read` that names no resource.
/// The message does not echo the `uri`.
const NO_RESOURCE: &str = "resource not found";

/// The result or the error that is sent for `outcome`.
///
/// A `Legacy` request gets the body and the errors as they are. A `Modern`
/// request gets the keys of [`modern`] on a result, `INVALID_PARAMS` for a
/// resource that does not exist (MCP 2026-07-28 basic/index forbids -32002)
/// and, for refused tool arguments, a result with `isError: true` (MCP
/// 2026-07-28 server/tools).
pub(crate) fn wrap(era: &Era, outcome: Result<Answer, Refusal>) -> Result<Value, RpcError> {
    match (era, outcome) {
        (_, Err(Refusal::Error(error))) | (Era::Legacy, Err(Refusal::ToolArguments(error))) => {
            Err(error)
        }
        (Era::Legacy, Err(Refusal::ResourceNotFound)) => {
            Err(RpcError::new(RESOURCE_NOT_FOUND, NO_RESOURCE))
        }
        (Era::Modern, Err(Refusal::ResourceNotFound)) => {
            Err(RpcError::new(INVALID_PARAMS, NO_RESOURCE))
        }
        (Era::Modern, Err(Refusal::ToolArguments(error))) => {
            Ok(modern(tool_error(&error.message), false))
        }
        (Era::Legacy, Ok(answer)) => Ok(answer.body),
        (Era::Modern, Ok(answer)) => Ok(modern(answer.body, answer.cacheable)),
    }
}

/// `body` with the keys of a 2026-07-28 result added: `resultType`, the
/// server's identity in `_meta` and, when `cacheable`, `ttlMs` and
/// `cacheScope`.
fn modern(mut body: Value, cacheable: bool) -> Value {
    let Some(result) = body.as_object_mut() else { return body };
    result.insert("resultType".into(), "complete".into());
    // The keys that `_meta` already holds are kept; a `_meta` that is not an
    // object is replaced.
    let meta = result.entry("_meta").or_insert(Value::Null);
    let mut keys = meta.as_object_mut().map(std::mem::take).unwrap_or_default();
    let server = json!({ "name": "xlsx-graft-mcp", "version": xlsx_graft_core::version() });
    keys.insert(SERVER_INFO_KEY.into(), server);
    *meta = keys.into();
    if cacheable {
        result.insert("ttlMs".into(), TTL_MS.into());
        result.insert("cacheScope".into(), "public".into());
    }
    body
}

/// A `tools/call` result that reports `message` as the tool's error.
fn tool_error(message: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true,
    })
}

#[cfg(test)]
mod tests;
