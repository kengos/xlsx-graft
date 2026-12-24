//! The resource methods (MCP 2026-07-28 resources). `resources/read` answers
//! with the text of a file of the embedded skill (`skill://…`) or of a
//! reference page (`xlsx-graft://reference/<page>`), both from
//! [`xlsx_graft_reference`]. The `resources/list` and
//! `resources/templates/list` results are empty lists.

use crate::methods::Refusal;
use crate::rpc::{INVALID_PARAMS, RpcError};
use serde_json::{Value, json};
use xlsx_graft_reference::{page, skill_file};

/// The `resources/list` result: an empty list.
pub(crate) fn list() -> Value {
    json!({ "resources": [] })
}

/// The `resources/templates/list` result: an empty list.
pub(crate) fn templates() -> Value {
    json!({ "resourceTemplates": [] })
}

/// The `resources/read` result: one content, the skill file or the reference
/// page whose URI is `params.uri`.
///
/// A `params` with no string `uri` is an `INVALID_PARAMS` error. A `uri` that
/// is the URI of neither a skill file nor a page is
/// [`Refusal::ResourceNotFound`]. Neither error message holds `params.uri`.
pub(crate) fn read(params: &Value) -> Result<Value, Refusal> {
    let uri = params
        .get("uri")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(INVALID_PARAMS, "resources/read needs a string `uri`"))?;
    let (uri, mime_type, text) = skill_file(uri)
        .map(|file| (file.uri().to_owned(), file.mime_type(), file.text()))
        .or_else(|_| page(uri).map(|page| (page.uri(), page.mime_type(), page.body())))
        .map_err(|_| Refusal::ResourceNotFound)?;
    Ok(json!({ "contents": [{ "uri": uri, "mimeType": mime_type, "text": text }] }))
}
