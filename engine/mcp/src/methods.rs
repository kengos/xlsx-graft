//! The table of methods: which function answers each JSON-RPC method name,
//! and whether its result may be cached.

use crate::era::Era;
use crate::rpc::{METHOD_NOT_FOUND, RpcError, clip};
use crate::{Context, discover, handshake, resources, skills, tools};
use serde_json::{Value, json};

/// A method's result before `envelope::wrap` adds the keys of MCP 2026-07-28.
pub(crate) struct Answer {
    /// The result's own keys.
    pub(crate) body: Value,
    /// Whether the result gets `ttlMs` and `cacheScope` when the request
    /// names its revision (MCP 2026-07-28 `CacheableResult`).
    pub(crate) cacheable: bool,
}

/// Answers `method`, or returns its error, such as the one for a method this
/// server does not have.
pub(crate) fn answer(
    method: &str,
    params: &Value,
    _era: &Era,
    context: &Context,
) -> Result<Answer, RpcError> {
    match method {
        "initialize" => Ok(uncached(handshake::initialize(params))),
        "ping" => Ok(uncached(json!({}))),
        "tools/list" => Ok(cacheable(tools::list())),
        "tools/call" => tools::call(params, context).map(uncached),
        "server/discover" => Ok(cacheable(discover::result())),
        "resources/list" => Ok(cacheable(resources::list())),
        "resources/templates/list" => Ok(cacheable(resources::templates())),
        "resources/read" => resources::read(params).map(cacheable),
        "skills/list" => Ok(cacheable(skills::list())),
        "skills/get" => skills::get(params).map(cacheable),
        _ => Err(RpcError::new(
            METHOD_NOT_FOUND,
            format!("unknown method: {}", clip(method)),
        )),
    }
}

/// A result that may be cached.
fn cacheable(body: Value) -> Answer {
    Answer {
        body,
        cacheable: true,
    }
}

/// A result that gets no cache keys.
fn uncached(body: Value) -> Answer {
    Answer {
        body,
        cacheable: false,
    }
}
