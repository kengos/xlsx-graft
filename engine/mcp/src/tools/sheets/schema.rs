//! The JSON Schemas of the `sheets` tool: its arguments and the
//! `structuredContent` of its result.

use crate::tools::schema;
use serde_json::{Value, json};

/// `{ path }` and nothing else.
pub(super) fn input() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {
                "type": "string",
                "description": "The workbook whose sheets to list. A relative path is read from the server's working directory.",
            },
        },
        "required": ["path"],
        "additionalProperties": false,
    })
}

/// One sheet: its index, name, kind and state, and `nameTidied` when the
/// name is not the workbook's own.
fn sheet() -> Value {
    json!({
        "type": "object",
        "properties": {
            "index": { "type": "integer" },
            "name": { "type": "string" },
            "nameTidied": { "type": "boolean" },
            "kind": {
                "type": "string",
                "enum": ["worksheet", "chartsheet", "dialogsheet", "macrosheet", "unknown"],
            },
            "state": { "type": "string", "enum": ["visible", "hidden", "veryHidden"] },
        },
        "required": ["index", "name", "kind", "state"],
    })
}

/// The result: `ok`, `error`, `diagnostics` and `sheets`.
pub(super) fn output() -> Value {
    json!({
        "type": "object",
        "properties": {
            "ok": { "type": "boolean" },
            "error": schema::error(),
            "diagnostics": schema::diagnostics(),
            "sheets": { "type": "array", "items": sheet() },
        },
        "required": ["ok", "error", "diagnostics", "sheets"],
    })
}
