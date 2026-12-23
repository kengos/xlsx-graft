//! The table of methods: which function answers each JSON-RPC method name.

use crate::rpc::{METHOD_NOT_FOUND, RpcError, clip};
use crate::{Context, handshake, tools};
use serde_json::{Value, json};

/// Answers `method` with its result, or the error for a method this server
/// does not have.
pub(crate) fn answer(method: &str, params: &Value, context: &Context) -> Result<Value, RpcError> {
    match method {
        "initialize" => Ok(handshake::initialize(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tools::list()),
        "tools/call" => tools::call(params, context),
        _ => Err(RpcError::new(
            METHOD_NOT_FOUND,
            format!("unknown method: {}", clip(method)),
        )),
    }
}
