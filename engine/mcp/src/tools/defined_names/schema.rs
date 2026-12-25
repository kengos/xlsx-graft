//! The JSON Schemas of the `defined_names` tool: its arguments and the
//! `structuredContent` of its result.

use crate::tools::schema;
use serde_json::{Value, json};

/// `{ path, name? }` and nothing else.
pub(super) fn input() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {
                "type": "string",
                "description": "The workbook whose defined names to list. A relative path is read from the server's working directory.",
            },
            "name": {
                "type": "string",
                "description": "Lists only the definitions of this name, without regard to letter case. The argument and each name are compared as the result writes a name.",
            },
        },
        "required": ["path"],
        "additionalProperties": false,
    })
}

/// One definition: its name, scope, sheet index, formula or the reason the
/// formula is left out, and whether it is hidden.
fn defined_name() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string" },
            "nameTidied": { "type": "boolean" },
            "scope": { "type": ["string", "null"] },
            "scopeTidied": { "type": "boolean" },
            "sheetIndex": { "type": ["integer", "null"] },
            "formula": { "type": "string" },
            "formulaOmitted": { "type": "string" },
            "hidden": { "type": "boolean" },
        },
        "required": ["name", "scope", "sheetIndex", "hidden"],
    })
}

/// The result: `ok`, `error`, `diagnostics`, `definedNames` and `truncated`.
pub(super) fn output() -> Value {
    json!({
        "type": "object",
        "properties": {
            "ok": { "type": "boolean" },
            "error": schema::error(),
            "diagnostics": schema::diagnostics(),
            "definedNames": { "type": "array", "items": defined_name() },
            "truncated": { "type": "boolean" },
        },
        "required": ["ok", "error", "diagnostics", "definedNames", "truncated"],
    })
}
