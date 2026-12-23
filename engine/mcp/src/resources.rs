//! The resource methods (MCP 2026-07-28 resources). The server holds no
//! resource: the lists are empty, and every read is answered with the -32602
//! error `resource not found`.

use crate::rpc::{INVALID_PARAMS, RpcError};
use serde_json::{Value, json};

/// The `resources/list` result: an empty list.
pub(crate) fn list() -> Value {
    json!({ "resources": [] })
}

/// The `resources/templates/list` result: an empty list.
pub(crate) fn templates() -> Value {
    json!({ "resourceTemplates": [] })
}

/// `resources/read`: no `uri` names a resource. The error does not echo the
/// `uri`.
pub(crate) fn read(_params: &Value) -> Result<Value, RpcError> {
    Err(RpcError::new(INVALID_PARAMS, "resource not found"))
}
