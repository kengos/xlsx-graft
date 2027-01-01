//! No two documents and no limits make the read panic, and what it reports
//! is bounded: at most one diagnostic for each document, of strings that are
//! cut and hold no control character.

use super::read;
use proptest::prelude::*;
use serde_json::Value;
use xlsx_graft_diagnostics::Limit;
use xlsx_graft_template::DataLimits;

/// The pieces a document is put together from: the marks of YAML and JSON,
/// the keys of definitions, and text that must not reach a screen.
const PIECES: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    ": ",
    ", ",
    "\n",
    "\n  ",
    "\n    ",
    "- ",
    "\"",
    "'",
    "a",
    "b",
    "1",
    "-1.5e3",
    "1e999",
    ".nan",
    ".inf",
    "null",
    "true",
    "&x ",
    "*x",
    "!t ",
    "!!int ",
    "# ",
    "|\n",
    "---\n",
    "\\L",
    "\\e[31m",
    "\u{202e}",
    "\u{1b}",
    "\u{feff}",
    "名",
    "type: object",
    "type: array",
    "type: string",
    "\nproperties:\n  ",
    "items: ",
    "required: [a]",
    "enum: [a, b, c]",
    "displayFormats: [{ id: a }, { id: b }]",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
];

/// A document put together from [`PIECES`].
fn document() -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(proptest::sample::select(PIECES), 0..40)
        .prop_map(|pieces| pieces.concat().into_bytes())
}

/// Definitions that are well-formed, of fields nested as `depth` says.
fn definitions() -> impl Strategy<Value = Vec<u8>> {
    (1..12_usize, 1..6_usize, "[a-z]{1,8}").prop_map(|(depth, values, name)| {
        let values = vec!["v"; values].join(", ");
        format!(
            "type: object\nproperties:\n  {name}: {}{{ type: string, enum: [{values}] }}{}\n",
            "{ type: object, properties: { a: ".repeat(depth - 1),
            " } }".repeat(depth - 1)
        )
        .into_bytes()
    })
}

/// Limits of which each is small, 0 included; the sizes let some documents
/// through.
fn limits() -> impl Strategy<Value = DataLimits> {
    let small = || (0..12_u64).prop_map(Limit::policy_of);
    let size = || (0..400_u64).prop_map(Limit::policy_of);
    (
        (size(), size()),
        (small(), small(), small()),
        (small(), small(), small(), small(), small()),
    )
        .prop_map(|(sizes, input, schema)| DataLimits {
            max_definitions_bytes: sizes.0,
            max_params_bytes: sizes.1,
            max_input_depth: input.0,
            max_input_nodes: input.1,
            max_input_alias_events: input.2,
            max_schema_depth: schema.0,
            max_schema_nodes: schema.1,
            max_schema_enum_values: schema.2,
            max_schema_display_formats: schema.3,
            max_schema_key_path_chars: schema.4,
        })
}

/// Reads the two documents and checks what holds for any.
fn holds(definitions: Option<&[u8]>, params: &[u8], limits: &DataLimits) {
    let (data, diagnostics) = read(definitions, params, limits);
    let records = diagnostics.as_array().unwrap();
    assert_eq!(data.is_some(), records.is_empty(), "{diagnostics}");
    assert!(records.len() <= 2, "{diagnostics}");
    for record in records {
        // A message holds the key and the detail, and a sentence around them.
        bounded(&record["message"], 2 * 201 + 100);
        for value in record["args"].as_object().unwrap().values() {
            bounded(value, 201);
        }
        // What a fix raises the limit to is more than the limit.
        if let Some(needed) = record["args"]["needed"].as_u64() {
            assert!(
                needed > record["args"]["limit"].as_u64().unwrap(),
                "{record}"
            );
        }
    }
}

/// Asserts that `value`, when it is a string, is at most `most` characters,
/// none of them a control or a bidirectional one.
fn bounded(value: &Value, most: usize) {
    let Some(text) = value.as_str() else { return };
    assert!(text.chars().count() <= most, "{text:?}");
    assert!(
        !text.contains(|c: char| c.is_control() || c == '\u{202e}'),
        "{text:?}"
    );
}

proptest! {
    #[test]
    fn any_bytes(
        definitions in proptest::option::of(proptest::collection::vec(any::<u8>(), 0..64)),
        params in proptest::collection::vec(any::<u8>(), 0..64),
    ) {
        holds(definitions.as_deref(), &params, &DataLimits::default());
    }

    #[test]
    fn any_document(definitions in proptest::option::of(document()), params in document()) {
        holds(definitions.as_deref(), &params, &DataLimits::default());
    }

    #[test]
    fn any_document_under_small_limits(
        definitions in proptest::option::of(prop_oneof![document(), definitions()]),
        params in document(),
        limits in limits(),
    ) {
        holds(definitions.as_deref(), &params, &limits);
    }
}
