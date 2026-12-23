//! The skill methods of the `io.modelcontextprotocol/skills` extension. The
//! server holds no skill: the list is empty, and every get is answered with
//! the -32602 error `skill not found`.

use crate::rpc::{INVALID_PARAMS, RpcError};
use serde_json::{Value, json};

/// The `skills/list` result: an empty list.
pub(crate) fn list() -> Value {
    json!({ "skills": [] })
}

/// `skills/get`: no `uri` names a skill. The error does not echo the `uri`.
pub(crate) fn get(_params: &Value) -> Result<Value, RpcError> {
    Err(RpcError::new(INVALID_PARAMS, "skill not found"))
}
