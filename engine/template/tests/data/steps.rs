//! Each limit set by the policy to a low value: a document exactly at it is
//! read, and one a step over it is refused under the policy key of that limit.

use super::documents::{
    aliases, enum_of, fields, fields_nested, formats, nested, path_of, values, with,
};
use super::{admits_definitions, admits_params, refused_definitions, refused_params};
use serde_json::{Value, json};

/// Asserts that the one diagnostic is decided by `key` at 5, for a document
/// that needs 6.
fn over_five(diagnostics: &Value, key: &str) {
    assert_eq!(diagnostics.as_array().unwrap().len(), 1, "{diagnostics}");
    assert_eq!(
        diagnostics[0]["decidedBy"],
        json!({"kind": "limit", "name": key, "value": 5, "source": "policy"})
    );
    assert_eq!(
        diagnostics[0]["fix"],
        json!({"in": "policy", "line": format!("{key}: 6")})
    );
}

#[test]
fn the_size_of_the_params() {
    let limits = with(|l| &mut l.max_params_bytes, 5);
    admits_params("{}   ", &limits);
    over_five(&refused_params("{}    ", &limits), "maxParamsBytes");
}

#[test]
fn the_size_of_the_definitions() {
    let definitions = "type: object\n";
    let limits = with(|l| &mut l.max_definitions_bytes, 13);
    admits_definitions(definitions, &limits);
    let limits = with(|l| &mut l.max_definitions_bytes, 12);
    let diagnostics = refused_definitions(definitions, &limits);
    assert_eq!(
        diagnostics[0]["fix"],
        json!({"in": "policy", "line": "maxDefinitionsBytes: 13"})
    );
    let limits = with(|l| &mut l.max_definitions_bytes, 5);
    over_five(
        &refused_definitions("a: {} ", &limits),
        "maxDefinitionsBytes",
    );
}

#[test]
fn the_depth_of_a_document() {
    let limits = with(|l| &mut l.max_input_depth, 5);
    admits_params(&nested(5), &limits);
    over_five(&refused_params(&nested(6), &limits), "maxInputDepth");
}

/// The limits on a document hold for the definitions as for the params.
#[test]
fn the_limits_on_a_document_hold_for_the_definitions() {
    let limits = with(|l| &mut l.max_input_depth, 5);
    admits_definitions(&fields_nested(3), &limits);
    over_five(
        &refused_definitions(&fields_nested(4), &limits),
        "maxInputDepth",
    );
    let limits = with(|l| &mut l.max_input_nodes, 5);
    admits_definitions("type: object\ntitle: a\n", &limits);
    over_five(
        &refused_definitions("type: object\ntitle: a\nversion: b\n", &limits),
        "maxInputNodes",
    );
    let limits = with(|l| &mut l.max_input_alias_events, 5);
    let required = |n: usize| {
        format!(
            "type: object\ntitle: &x a\nrequired: [{}]\nproperties: {{ a: {{ type: string }} }}\n",
            vec!["*x"; n].join(", ")
        )
    };
    admits_definitions(&required(5), &limits);
    over_five(
        &refused_definitions(&required(6), &limits),
        "maxInputAliasEvents",
    );
}

#[test]
fn the_values_of_a_document() {
    let limits = with(|l| &mut l.max_input_nodes, 5);
    admits_params(&values(5), &limits);
    over_five(&refused_params(&values(6), &limits), "maxInputNodes");
}

#[test]
fn the_values_the_aliases_stand_for() {
    let limits = with(|l| &mut l.max_input_alias_events, 5);
    admits_params(&aliases(5), &limits);
    over_five(&refused_params(&aliases(6), &limits), "maxInputAliasEvents");
}

#[test]
fn the_depth_of_the_fields() {
    let limits = with(|l| &mut l.max_schema_depth, 5);
    admits_definitions(&fields_nested(5), &limits);
    over_five(
        &refused_definitions(&fields_nested(6), &limits),
        "maxSchemaDepth",
    );
}

#[test]
fn the_number_of_the_fields() {
    let limits = with(|l| &mut l.max_schema_nodes, 5);
    admits_definitions(&fields(5), &limits);
    over_five(&refused_definitions(&fields(6), &limits), "maxSchemaNodes");
}

#[test]
fn the_values_of_an_enum() {
    let limits = with(|l| &mut l.max_schema_enum_values, 5);
    admits_definitions(&enum_of(5), &limits);
    over_five(
        &refused_definitions(&enum_of(6), &limits),
        "maxSchemaEnumValues",
    );
}

#[test]
fn the_formats_of_a_field() {
    let limits = with(|l| &mut l.max_schema_display_formats, 5);
    admits_definitions(&formats(5), &limits);
    over_five(
        &refused_definitions(&formats(6), &limits),
        "maxSchemaDisplayFormats",
    );
}

#[test]
fn the_path_of_a_field() {
    let limits = with(|l| &mut l.max_schema_key_path_chars, 5);
    admits_definitions(&path_of(5), &limits);
    over_five(
        &refused_definitions(&path_of(6), &limits),
        "maxSchemaKeyPathChars",
    );
}
