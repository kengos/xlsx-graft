//! The reference pages of the write ops against the decoders that read the
//! ops: the ops of the JSON Schema are the ops a session takes, the keys of
//! each object of the Schema are the keys its decoder takes, each key of the
//! JSON of rows and of a cell is one the decoder does not refuse as
//! `unknown_key`, and the example sessions of the pages are `ok`.

use crate::report::FailOn;
use crate::rows::column::ColumnType;
use crate::rules::RULES_KEYS;
use crate::support::played;
use crate::walk::{KeyPath, Reporter, Side};
use crate::write::apply::VALID;
use crate::write::content_op::{
    ALERT_KEYS, CONDITIONAL_FORMAT_KEYS, DATA_VALIDATION_KEYS, POINT_KEYS, PROMPT_KEYS,
    REMOVE_KEYS, enum_names,
};
use crate::write::content_op::{ALLOW, CELL_KEYS};
use crate::write::content_op::{
    COLUMN_WIDTH_KEYS, FREEZE_PANES_KEYS, MERGE_KEYS, PROTECT_SHEET_KEYS, ROW_HEIGHT_KEYS,
    UNMERGE_KEYS, UNPROTECT_SHEET_KEYS,
};
use crate::write::op::{
    CREATE_KEYS, DEFAULT_FONT_KEYS, DEFAULT_KEYS, OPEN_KEYS, PROPERTIES_KEYS, SAVE_KEYS,
};
use crate::write::row_stream::ROWS_KEYS;
use crate::write::sheet_op::{
    ACTIVATE_SHEET_KEYS, ADD_SHEET_KEYS, DELETE_SHEET_KEYS, MOVE_SHEET_KEYS,
    REMOVE_DEFINED_NAME_KEYS, RENAME_SHEET_KEYS, SET_DEFINED_NAME_KEYS, SET_SHEET_STATE_KEYS,
    STATES,
};
use crate::write::style_op::{
    ALIGNMENT_KEYS, BORDER_EDGE_KEYS, BORDER_KEYS, BORDER_STYLES, FILL_KEYS, FONT_KEYS,
    HORIZONTALS, PATTERNS, STYLE_KEYS, STYLE_PROTECTION_KEYS, THEME_COLOR_KEYS, UNDERLINES,
    VERTICAL_ALIGNS, VERTICALS,
};
use serde_json::Value;
use std::collections::BTreeSet;
use xlsx_graft_cell::ErrorValue;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_reference::page;

/// The Schema page, read.
fn schema() -> Value {
    let page = page("xlsx-graft://reference/write-ops-schema").expect("the Schema page");
    serde_json::from_str(page.body()).expect("the Schema is JSON")
}

/// The keys of the `properties` of the definition `name` of the Schema.
fn keys_of(schema: &Value, name: &str) -> BTreeSet<String> {
    schema["$defs"][name]["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("$defs/{name} has no properties"))
        .keys()
        .cloned()
        .collect()
}

fn set(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(ToString::to_string).collect()
}

#[test]
fn the_ops_of_the_schema_are_the_ops_a_session_takes() {
    let schema = schema();
    let in_schema: BTreeSet<String> = schema["properties"]["op"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap().to_string())
        .collect();
    let mut taken = set(&VALID);
    taken.extend(set(&["create", "open"]));
    assert_eq!(in_schema, taken);
    let branches: BTreeSet<String> = schema["allOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|branch| {
            branch["if"]["properties"]["op"]["const"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(branches, taken);
}

#[test]
fn the_keys_of_each_object_of_the_schema_are_the_keys_its_decoder_takes() {
    let schema = schema();
    let allow: Vec<&str> = ALLOW.iter().map(|(key, _)| *key).collect();
    let rows: Vec<&str> = ROWS_KEYS
        .iter()
        .copied()
        .chain(["columns", "rows"])
        .collect();
    let table: Vec<(&str, &[&str])> = vec![
        ("createOp", CREATE_KEYS),
        ("openOp", OPEN_KEYS),
        ("saveOp", SAVE_KEYS),
        ("defaultSettings", DEFAULT_KEYS),
        ("defaultFont", DEFAULT_FONT_KEYS),
        ("saveProperties", PROPERTIES_KEYS),
        ("addSheetOp", ADD_SHEET_KEYS),
        ("renameSheetOp", RENAME_SHEET_KEYS),
        ("deleteSheetOp", DELETE_SHEET_KEYS),
        ("moveSheetOp", MOVE_SHEET_KEYS),
        ("setSheetStateOp", SET_SHEET_STATE_KEYS),
        ("activateSheetOp", ACTIVATE_SHEET_KEYS),
        ("setDefinedNameOp", SET_DEFINED_NAME_KEYS),
        ("removeDefinedNameOp", REMOVE_DEFINED_NAME_KEYS),
        ("styleOp", STYLE_KEYS),
        ("font", FONT_KEYS),
        ("fill", FILL_KEYS),
        ("border", BORDER_KEYS),
        ("borderEdge", BORDER_EDGE_KEYS),
        ("themeColor", THEME_COLOR_KEYS),
        ("alignment", ALIGNMENT_KEYS),
        ("styleProtection", STYLE_PROTECTION_KEYS),
        ("rowsOp", &rows),
        ("cellOp", CELL_KEYS),
        ("mergeOp", MERGE_KEYS),
        ("unmergeOp", UNMERGE_KEYS),
        ("columnWidthOp", COLUMN_WIDTH_KEYS),
        ("rowHeightOp", ROW_HEIGHT_KEYS),
        ("freezePanesOp", FREEZE_PANES_KEYS),
        ("protectSheetOp", PROTECT_SHEET_KEYS),
        ("unprotectSheetOp", UNPROTECT_SHEET_KEYS),
        ("allow", &allow),
        ("dataValidationOp", DATA_VALIDATION_KEYS),
        ("conditionalFormatOp", CONDITIONAL_FORMAT_KEYS),
        ("removeDataValidationOp", REMOVE_KEYS),
        ("removeConditionalFormatOp", REMOVE_KEYS),
        ("rulePrompt", PROMPT_KEYS),
        ("ruleAlert", ALERT_KEYS),
        ("rulePoint", POINT_KEYS),
        (
            "ruleBoundTag",
            &["number", "date", "time", "datetime", "formula", "string"],
        ),
    ];
    for (name, keys) in table {
        assert_eq!(keys_of(&schema, name), set(keys), "$defs/{name}");
    }
}

/// The values of the `enum` of the key `key` of the definition `name` of the
/// Schema.
fn enum_of(schema: &Value, name: &str, key: &str) -> BTreeSet<String> {
    schema["$defs"][name]["properties"][key]["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("$defs/{name}/{key} has no enum"))
        .iter()
        .map(|value| value.as_str().unwrap().to_string())
        .collect()
}

/// The names of a table of the decoder that pairs each name with the value
/// the decoder reads it as.
fn names<T>(table: &[(&str, T)]) -> BTreeSet<String> {
    table.iter().map(|(name, _)| name.to_string()).collect()
}

#[test]
fn the_enums_of_the_schema_are_the_names_the_decoder_takes() {
    let schema = schema();
    let table = vec![
        ("setSheetStateOp", "state", names(&STATES)),
        ("font", "underline", names(&UNDERLINES)),
        ("font", "verticalAlign", names(&VERTICAL_ALIGNS)),
        ("fill", "pattern", names(&PATTERNS)),
        ("borderEdge", "style", names(&BORDER_STYLES)),
        ("alignment", "horizontal", names(&HORIZONTALS)),
        ("alignment", "vertical", names(&VERTICALS)),
    ];
    for (name, key, taken) in table {
        assert_eq!(enum_of(&schema, name, key), taken, "$defs/{name}/{key}");
    }
}

#[test]
fn the_enums_of_the_rule_ops_of_the_schema_are_the_names_the_decoder_takes() {
    let schema = schema();
    let table = [
        ("dataValidationOp", "type"),
        ("dataValidationOp", "operator"),
        ("conditionalFormatOp", "rule"),
        ("conditionalFormatOp", "operator"),
        ("conditionalFormatOp", "period"),
        ("conditionalFormatOp", "iconSet"),
        ("rulePoint", "type"),
        ("ruleAlert", "style"),
    ];
    for (name, key) in table {
        let taken: BTreeSet<String> = enum_names(&format!("{name}/{key}"))
            .into_iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(enum_of(&schema, name, key), taken, "$defs/{name}/{key}");
    }
}

#[test]
fn the_keys_of_the_rules_of_the_schema_are_the_keys_the_rules_take() {
    assert_eq!(keys_of(&schema(), "rules"), set(&RULES_KEYS));
}

/// ColumnType, ErrorValue and `failOn` are types of other modules or crates
/// with no list of every value to compare with, so only the direction from the
/// Schema to the decoder is checked: each value the Schema lists is read.
#[test]
fn each_column_type_error_value_and_fail_on_of_the_schema_is_read() {
    let schema = schema();
    let types = enum_of(&schema, "column", "type");
    assert_eq!(types.len(), 8);
    for name in &types {
        assert_eq!(
            ColumnType::from_name(name).map(ColumnType::name),
            Some(name.as_str())
        );
    }
    let errors = enum_of(&schema, "cellTags", "error");
    assert_eq!(errors.len(), 8);
    for text in &errors {
        assert!(ErrorValue::from_text(text).is_some(), "{text}");
    }
    let fail_on = enum_of(&schema, "rules", "failOn");
    assert_eq!(fail_on.len(), 2);
    for value in &fail_on {
        let op = serde_json::json!({"op":"create","rules":{"failOn":value}}).to_string();
        let text = format!("{op}\n{{\"op\":\"addSheet\",\"name\":\"S\"}}\n{{\"op\":\"save\"}}\n");
        assert_ok(&text, value);
    }
    for value in &fail_on {
        let mut diagnostics = Diagnostics::new();
        let mut reporter = Reporter::new(Side::Rules, &mut diagnostics);
        let value = Value::String(value.clone());
        assert!(FailOn::read(&value, &KeyPath::default(), &mut reporter).is_some());
        assert!(!reporter.failed());
    }
}

/// A session whose fourth line is `op`, after a `create`, an `addSheet` of
/// the sheet `S` and a `style` op that declares the style `x`, and that ends
/// with `save`.
fn session(op: &str) -> String {
    [
        r#"{"op":"create"}"#,
        r#"{"op":"addSheet","name":"S"}"#,
        r#"{"op":"style","name":"x"}"#,
        op,
        r#"{"op":"save"}"#,
    ]
    .join("\n")
        + "\n"
}

/// Asserts that the session `text` is `ok` and has no diagnostic; `label`
/// names the sample in the failure message.
fn assert_ok(text: &str, label: &str) {
    let (report, _) = played(text, None);
    assert_eq!(report["ok"], true, "{label}: {report}");
    assert_eq!(report["diagnostics"], Value::Array(Vec::new()), "{label}");
}

/// The JSON of a tagged cell that holds the key `key`: the key with a sample
/// value the decoder reads, and, for `result` and `array`, a `formula` as
/// well, because the decoder refuses either key without a `formula`.
fn cell_with(key: &str) -> Value {
    let sample = match key {
        "style" | "string" => "x".into(),
        "value" | "number" => 1.into(),
        "bool" => true.into(),
        "formula" => "1+1".into(),
        "result" => 1.into(),
        "array" => "A1".into(),
        "date" => "2024-01-01".into(),
        "time" => "01:00".into(),
        "datetime" => "2024-01-01T01:00".into(),
        "duration" => "1:00".into(),
        "error" => "#N/A".into(),
        other => panic!("no sample for the cell key {other}"),
    };
    let mut cell = serde_json::Map::new();
    if matches!(key, "result" | "array") {
        cell.insert("formula".into(), "1+1".into());
    }
    cell.insert(key.into(), sample);
    Value::Object(cell)
}

#[test]
fn a_row_with_a_key_of_the_schema_is_read_without_a_diagnostic() {
    let schema = schema();
    let samples = |name: &str, key: &str| -> Value {
        match (name, key) {
            ("row", "row") => 1.into(),
            ("row", "height") => 10.into(),
            ("row", "cells") => Value::Array(Vec::new()),
            ("column", "type") => "string".into(),
            ("column", "style") => "x".into(),
            other => panic!("no sample for {other:?}"),
        }
    };
    let mut probed = 0;
    for key in keys_of(&schema, "row") {
        let mut row = serde_json::json!({ "cells": [] });
        row[&key] = samples("row", &key);
        let op = serde_json::json!({"op":"rows","sheet":"S","rows":[row]}).to_string();
        assert_ok(&session(&op), &format!("row {key}"));
        probed += 1;
    }
    for key in keys_of(&schema, "column") {
        let column = serde_json::json!({ (key.as_str()): samples("column", &key) });
        let op =
            serde_json::json!({"op":"rows","sheet":"S","columns":[column],"rows":[]}).to_string();
        assert_ok(&session(&op), &format!("column {key}"));
        probed += 1;
    }
    assert_eq!(probed, 5);
}

#[test]
fn a_cell_with_a_key_of_the_schema_is_read_without_a_diagnostic() {
    let schema = schema();
    let keys = keys_of(&schema, "cellTags");
    assert_eq!(keys.len(), 13);
    for key in keys {
        let cell = cell_with(&key);
        let row = serde_json::json!({ "cells": [cell.clone()] });
        let rows = serde_json::json!({"op":"rows","sheet":"S","rows":[row]}).to_string();
        assert_ok(&session(&rows), &format!("rows {key}"));
        let mut op = serde_json::json!({"op":"cell","sheet":"S","at":"A1"});
        op.as_object_mut()
            .unwrap()
            .extend(cell.as_object().unwrap().clone());
        assert_ok(&session(&op.to_string()), &format!("cell {key}"));
    }
}

/// The `reason` and `hint` of the first diagnostic of the session `text`.
fn first_fault(text: &str) -> (String, String) {
    let (report, _) = played(text, None);
    let args = &report["diagnostics"][0]["args"];
    (
        args["reason"].as_str().unwrap().to_string(),
        args["hint"].as_str().unwrap().to_string(),
    )
}

#[test]
fn the_cell_op_of_the_schema_requires_what_the_decoder_requires() {
    // A `cell` op with no tag and no `style` is refused as `required` by the
    // decoder. So is one with `replaceFormat` true and no `style` on a sheet
    // of an opened workbook (the test
    // `replace_format_without_a_style_is_required_style_at_the_cell` in
    // existing_cells.rs plays that session, because it needs a workbook to
    // open).
    let bare = r#"{"op":"cell","sheet":"S","at":"A1"}"#;
    assert_eq!(
        first_fault(&session(bare)),
        ("required".to_string(), "value".to_string())
    );
    // The Schema of the `cell` op states both: one of `style` and the ten
    // tags is required, and `replaceFormat` true requires `style`.
    let schema = schema();
    let cell_op = &schema["$defs"]["cellOp"];
    let required_in = |branches: &Value| -> BTreeSet<String> {
        branches
            .as_array()
            .unwrap()
            .iter()
            .map(|branch| {
                let keys = branch["required"].as_array().unwrap();
                assert_eq!(keys.len(), 1);
                keys[0].as_str().unwrap().to_string()
            })
            .collect()
    };
    let tags: BTreeSet<String> = keys_of(&schema, "cellTags")
        .into_iter()
        .filter(|key| !matches!(key.as_str(), "style" | "result" | "array"))
        .collect();
    let mut one_of_these = tags;
    one_of_these.insert("style".to_string());
    assert_eq!(required_in(&cell_op["anyOf"]), one_of_these);
    assert_eq!(
        cell_op["if"],
        serde_json::json!({"properties":{"replaceFormat":{"const":true}},"required":["replaceFormat"]})
    );
    assert_eq!(cell_op["then"], serde_json::json!({"required":["style"]}));
}

#[test]
fn a_cell_op_of_only_value_null_is_refused_as_required_on_a_sheet_the_session_added() {
    // The session refuses the op as `required` (the hint is `value`) because
    // the sheet it added has no cell to empty. The Schema accepts the op: the
    // `anyOf` of the `cell` op has a branch that requires `value` (see
    // rows-json).
    let empty = r#"{"op":"cell","sheet":"S","at":"A1","value":null}"#;
    assert_eq!(
        first_fault(&session(empty)),
        ("required".to_string(), "value".to_string())
    );
    let schema = schema();
    let branches = schema["$defs"]["cellOp"]["anyOf"].as_array().unwrap();
    assert!(branches.contains(&serde_json::json!({"required":["value"]})));
    let types = schema["$defs"]["cellTags"]["properties"]["value"]["type"]
        .as_array()
        .unwrap();
    assert!(types.contains(&serde_json::json!("null")));
}

/// The lines of the ```` ```ndjson ```` fences of the page `name`, one string
/// for each fence.
fn examples(name: &str) -> Vec<String> {
    let body = page(&format!("xlsx-graft://reference/{name}"))
        .unwrap()
        .body();
    let mut found = Vec::new();
    let mut current: Option<String> = None;
    for line in body.lines() {
        match (&mut current, line.trim()) {
            (None, "```ndjson") => current = Some(String::new()),
            (Some(_), "```") => found.extend(current.take()),
            (Some(text), _) => {
                text.push_str(line);
                text.push('\n');
            }
            (None, _) => {}
        }
    }
    found
}

#[test]
fn the_example_sessions_of_the_pages_are_ok() {
    let mut run = 0;
    for name in ["write-ops", "write-ops-content", "write-ops-cell-rules"] {
        let sessions = examples(name);
        assert_eq!(
            sessions.len(),
            if name == "write-ops-cell-rules" { 2 } else { 1 },
            "{name}"
        );
        for text in sessions {
            let (report, bytes) = played(&text, None);
            assert_eq!(report["ok"], true, "{name}: {report}");
            assert_eq!(report["diagnostics"], Value::Array(Vec::new()), "{name}");
            assert!(bytes.is_some(), "{name}");
            run += 1;
        }
    }
    assert_eq!(run, 4);
}
