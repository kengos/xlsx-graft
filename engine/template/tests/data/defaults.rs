//! The default of every limit, and that the ones docdefs has a default for
//! are docdefs' own.

use docdefs::{SchemaLimits, yaml};
use xlsx_graft_diagnostics::Limit;
use xlsx_graft_template::DataLimits;

#[test]
fn every_limit_has_its_default() {
    assert_eq!(
        DataLimits::default(),
        DataLimits {
            max_definitions_bytes: Limit::default_of(1_048_576),
            max_params_bytes: Limit::default_of(1_048_576),
            max_input_depth: Limit::default_of(120),
            max_input_nodes: Limit::default_of(4_000_000),
            max_input_alias_events: Limit::default_of(100_000),
            max_schema_depth: Limit::default_of(16),
            max_schema_nodes: Limit::default_of(4_096),
            max_schema_enum_values: Limit::default_of(256),
            max_schema_display_formats: Limit::default_of(256),
            max_schema_key_path_chars: Limit::default_of(1_000),
        }
    );
}

#[test]
fn the_hard_maxes_of_the_depths_are_literal() {
    assert_eq!(DataLimits::HARD_MAX_INPUT_DEPTH, 120);
    assert_eq!(DataLimits::HARD_MAX_SCHEMA_DEPTH, 64);
}

/// A docdefs that changes a default fails here, so that the change is
/// decided on rather than inherited.
#[test]
fn the_defaults_other_than_the_sizes_are_those_of_docdefs() {
    let ours = DataLimits::default();
    let document = yaml::Limits::default();
    let schema = SchemaLimits::default();
    for (limit, theirs) in [
        (ours.max_input_depth, document.depth()),
        (ours.max_input_nodes, document.nodes()),
        (ours.max_input_alias_events, document.alias_events()),
        (ours.max_schema_depth, schema.depth()),
        (ours.max_schema_nodes, schema.nodes()),
        (ours.max_schema_enum_values, schema.enum_values()),
        (ours.max_schema_display_formats, schema.display_formats()),
        (ours.max_schema_key_path_chars, schema.key_path()),
    ] {
        assert_eq!(limit.value, theirs as u64);
    }
}
