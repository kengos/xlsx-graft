//! Each limit raised past its default by the policy: a document one step
//! over the default is refused under the default and read under the raised
//! limit. The two depths go up to their hard max, and no further.

use super::documents::{
    aliases, enum_of, fields, fields_nested, formats, nested, path_of, values_by_aliases, with,
};
use super::{
    admits_definitions, admits_params, on_a_deep_stack, refused_definitions, refused_params,
};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::Limit;
use xlsx_graft_template::DataLimits;

/// Asserts that the one diagnostic says the document needs one more than
/// `default`, the default of `key`.
fn over_default(diagnostics: &Value, key: &str, default: u64) {
    assert_eq!(diagnostics.as_array().unwrap().len(), 1, "{diagnostics}");
    assert_eq!(
        diagnostics[0]["decidedBy"],
        json!({"kind": "limit", "name": key, "value": default, "source": "default"})
    );
    let needed = default + 1;
    assert_eq!(
        diagnostics[0]["fix"],
        json!({"in": "policy", "line": format!("{key}: {needed}")})
    );
}

/// `document` with spaces after it, `length` bytes in all.
fn padded(document: &str, length: usize) -> String {
    format!("{document}{}", " ".repeat(length - document.len()))
}

#[test]
fn the_size_of_the_definitions() {
    admits_definitions(&padded("type: object\n", 1_048_576), &DataLimits::default());
    let larger = padded("type: object\n", 1_048_577);
    over_default(
        &refused_definitions(&larger, &DataLimits::default()),
        "maxDefinitionsBytes",
        1_048_576,
    );
    admits_definitions(&larger, &with(|l| &mut l.max_definitions_bytes, 1_048_577));
}

#[test]
fn the_size_of_the_params() {
    admits_params(&padded("{}", 1_048_576), &DataLimits::default());
    let larger = padded("{}", 1_048_577);
    over_default(
        &refused_params(&larger, &DataLimits::default()),
        "maxParamsBytes",
        1_048_576,
    );
    admits_params(&larger, &with(|l| &mut l.max_params_bytes, 1_048_577));
}

/// The values are aliases of one list: as many as the same document written
/// out. The limits on what aliases
/// stand for, as values and as text, are raised in both runs.
#[test]
fn the_values_of_a_document() {
    let larger = values_by_aliases(4_000_001);
    let mut limits = with(|l| &mut l.max_input_alias_events, 5_000_000);
    limits.max_params_bytes = Limit::policy_of(5_000_000);
    over_default(
        &refused_params(&larger, &limits),
        "maxInputNodes",
        4_000_000,
    );
    limits.max_input_nodes = Limit::policy_of(4_000_001);
    admits_params(&larger, &limits);
}

#[test]
fn the_values_the_aliases_stand_for() {
    let larger = aliases(100_001);
    over_default(
        &refused_params(&larger, &DataLimits::default()),
        "maxInputAliasEvents",
        100_000,
    );
    admits_params(&larger, &with(|l| &mut l.max_input_alias_events, 100_001));
}

#[test]
fn the_depth_of_the_fields() {
    on_a_deep_stack(|| {
        admits_definitions(&fields_nested(16), &DataLimits::default());
        let deeper = fields_nested(17);
        over_default(
            &refused_definitions(&deeper, &DataLimits::default()),
            "maxSchemaDepth",
            16,
        );
        admits_definitions(&deeper, &with(|l| &mut l.max_schema_depth, 17));
        admits_definitions(&fields_nested(64), &with(|l| &mut l.max_schema_depth, 64));
    });
}

#[test]
fn the_number_of_the_fields() {
    admits_definitions(&fields(4_096), &DataLimits::default());
    let larger = fields(4_097);
    over_default(
        &refused_definitions(&larger, &DataLimits::default()),
        "maxSchemaNodes",
        4_096,
    );
    admits_definitions(&larger, &with(|l| &mut l.max_schema_nodes, 5_000));
}

#[test]
fn the_values_of_an_enum() {
    let larger = enum_of(257);
    over_default(
        &refused_definitions(&larger, &DataLimits::default()),
        "maxSchemaEnumValues",
        256,
    );
    admits_definitions(&larger, &with(|l| &mut l.max_schema_enum_values, 257));
}

#[test]
fn the_formats_of_a_field() {
    let larger = formats(257);
    over_default(
        &refused_definitions(&larger, &DataLimits::default()),
        "maxSchemaDisplayFormats",
        256,
    );
    admits_definitions(&larger, &with(|l| &mut l.max_schema_display_formats, 257));
}

#[test]
fn the_path_of_a_field() {
    let larger = path_of(1_001);
    over_default(
        &refused_definitions(&larger, &DataLimits::default()),
        "maxSchemaKeyPathChars",
        1_000,
    );
    admits_definitions(&larger, &with(|l| &mut l.max_schema_key_path_chars, 1_001));
}

/// The diagnostic, without its words, of a document over the hard max `most`
/// of a depth that was set to 500.
fn over_hard_max(diagnostics: &Value, key: &str, most: u64) {
    assert_eq!(diagnostics.as_array().unwrap().len(), 1, "{diagnostics}");
    let needed = most + 1;
    assert_eq!(diagnostics[0]["args"]["limit"], json!(most));
    assert_eq!(diagnostics[0]["args"]["needed"], json!(needed));
    assert_eq!(
        diagnostics[0]["decidedBy"],
        json!({"kind": "limit", "name": key, "value": most, "source": "policy"})
    );
    assert_eq!(
        diagnostics[0]["fix"],
        json!({"in": "policy", "line": format!("{key}: {needed}")})
    );
}

#[test]
fn a_depth_past_its_hard_max_is_its_hard_max() {
    on_a_deep_stack(|| {
        let limits = with(|l| &mut l.max_input_depth, 500);
        admits_params(&nested(120), &limits);
        over_hard_max(&refused_params(&nested(121), &limits), "maxInputDepth", 120);
        let limits = with(|l| &mut l.max_schema_depth, 500);
        admits_definitions(&fields_nested(64), &limits);
        over_hard_max(
            &refused_definitions(&fields_nested(65), &limits),
            "maxSchemaDepth",
            64,
        );
    });
}

/// Each level of `properties` is two levels of the document, so the depth of
/// the document is the first of the two that is passed.
#[test]
fn fields_nested_through_properties_alone_go_59_deep() {
    let nested = |levels: usize| {
        format!(
            "{}type: object{}",
            "type: object, properties: { a: { ".repeat(levels),
            " } }".repeat(levels)
        )
    };
    on_a_deep_stack(move || {
        let limits = with(|l| &mut l.max_schema_depth, 64);
        admits_definitions(&format!("{{ {} }}", nested(59)), &limits);
        over_default(
            &refused_definitions(&format!("{{ {} }}", nested(60)), &limits),
            "maxInputDepth",
            120,
        );
    });
}

#[test]
fn every_limit_takes_the_largest_number() {
    let most = Limit::policy_of(u64::MAX);
    let limits = DataLimits {
        max_definitions_bytes: most,
        max_params_bytes: most,
        max_input_depth: most,
        max_input_nodes: most,
        max_input_alias_events: most,
        max_schema_depth: most,
        max_schema_nodes: most,
        max_schema_enum_values: most,
        max_schema_display_formats: most,
        max_schema_key_path_chars: most,
    };
    admits_params(&aliases(5), &limits);
    admits_definitions(&enum_of(5), &limits);
}
