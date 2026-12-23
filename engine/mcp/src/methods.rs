//! The table of methods: which function answers each JSON-RPC method name,
//! and whether its result may be cached.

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

/// Why a method has no `Answer`. `envelope::wrap` makes the response from it.
pub(crate) enum Refusal {
    /// An error that is the same for every request, such as the one for a
    /// method or a tool this server does not have.
    Error(RpcError),
    /// No resource has the `uri` of a `resources/read`.
    ResourceNotFound,
    /// The `arguments` of a `tools/call` do not match the tool's
    /// `inputSchema`: the `Err` of the tool's `run`.
    ToolArguments(RpcError),
}

impl From<RpcError> for Refusal {
    fn from(error: RpcError) -> Self {
        Self::Error(error)
    }
}

/// Answers `method`, or says why it cannot, such as for a method this server
/// does not have.
pub(crate) fn answer(method: &str, params: &Value, context: &Context) -> Result<Answer, Refusal> {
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
        "skills/get" => skills::get(params).map(cacheable).map_err(Refusal::from),
        _ => Err(Refusal::Error(RpcError::new(
            METHOD_NOT_FOUND,
            format!("unknown method: {}", clip(method)),
        ))),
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
