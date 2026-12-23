//! The resource methods (MCP 2026-07-28 resources). The server holds no
//! resource: the lists are empty, and every read is answered with the error
//! `resource not found`.

use crate::methods::Refusal;
use serde_json::{Value, json};

/// The `resources/list` result: an empty list.
pub(crate) fn list() -> Value {
    json!({ "resources": [] })
}

/// The `resources/templates/list` result: an empty list.
pub(crate) fn templates() -> Value {
    json!({ "resourceTemplates": [] })
}

/// `resources/read`: no `uri` names a resource.
pub(crate) fn read(_params: &Value) -> Result<Value, Refusal> {
    Err(Refusal::ResourceNotFound)
}
