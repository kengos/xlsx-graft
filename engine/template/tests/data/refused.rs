//! The documents that cannot be read: one case for each reason, with the
//! place and the words of the reader, and both documents at once.

use super::{read, refused_definitions, refused_params};
use serde_json::{Value, json};
use xlsx_graft_template::DataLimits;

/// The JSON of a `*_invalid` diagnostic.
fn invalid(code: &str, message: &str, args: Value) -> Value {
    json!({
        "code": code,
        "severity": "error",
        "message": message,
        "args": args,
        "location": {},
        "decidedBy": null,
        "fix": null,
    })
}

/// `type: object` and a key that is not one of the definitions.
const UNKNOWN_KEY: &str = "type: object\npropertis: {}\n";
/// An object with a key written twice.
const TWICE: &str = r#"{"a":1,"a":2}"#;

/// The diagnostic of [`UNKNOWN_KEY`].
fn unknown_key() -> Value {
    let detail = "propertis: unknown field `propertis`, expected one of `version`, `type`, `title`, `description`, `required`, `properties` at line 2, column 1";
    invalid(
        "definitions_invalid",
        "the definitions cannot be read (line 2, column 1): propertis: unknown field `propertis`, expected one of `version`, `type`, `title`, `description`, `required`, `properties` at line 2, column 1",
        json!({"key": "propertis", "reason": "not_allowed", "detail": detail, "line": 2, "column": 1}),
    )
}

/// The diagnostic of [`TWICE`].
fn twice() -> Value {
    invalid(
        "params_invalid",
        "the params cannot be read (line 1, column 8): the key `a` appears twice in one mapping",
        json!({"key": "", "reason": "not_allowed", "detail": "the key `a` appears twice in one mapping", "line": 1, "column": 8}),
    )
}

#[test]
fn a_problem_with_a_line_says_the_line() {
    assert_eq!(
        refused_definitions(UNKNOWN_KEY, &DataLimits::default()),
        json!([unknown_key()])
    );
    assert_eq!(
        refused_params(TWICE, &DataLimits::default()),
        json!([twice()])
    );
}

#[test]
fn a_problem_without_a_line_says_the_key() {
    assert_eq!(
        refused_definitions("type: array\n", &DataLimits::default()),
        json!([invalid(
            "definitions_invalid",
            "the definitions cannot be read at `type`: the definitions root must be `type: object` with `properties`",
            json!({"key": "type", "reason": "not_allowed", "detail": "the definitions root must be `type: object` with `properties`"}),
        )])
    );
}

#[test]
fn text_that_is_not_yaml_is_malformed() {
    assert_eq!(
        refused_params(r#"{"a": [1"#, &DataLimits::default()),
        json!([invalid(
            "params_invalid",
            "the params cannot be read (line 1, column 7): unclosed bracket '[' at line 1, column 7",
            json!({"key": "", "reason": "malformed", "detail": "unclosed bracket '[' at line 1, column 7", "line": 1, "column": 7}),
        )])
    );
    assert_eq!(
        refused_definitions("type: [\n", &DataLimits::default()),
        json!([invalid(
            "definitions_invalid",
            "the definitions cannot be read (line 1, column 7): unclosed bracket '[' at line 1, column 7",
            json!({"key": "", "reason": "malformed", "detail": "unclosed bracket '[' at line 1, column 7", "line": 1, "column": 7}),
        )])
    );
}

#[test]
fn a_number_that_is_not_finite_is_refused_at_its_key() {
    assert_eq!(
        refused_params("a: .nan", &DataLimits::default()),
        json!([invalid(
            "params_invalid",
            "the params cannot be read (line 1, column 4): the number `NaN` is not finite; NaN and infinity are not allowed",
            json!({"key": "a", "reason": "non_finite", "detail": "the number `NaN` is not finite; NaN and infinity are not allowed", "line": 1, "column": 4}),
        )])
    );
}

#[test]
fn bytes_that_are_not_utf_8_are_refused_in_either_document() {
    let args = json!({"key": "", "reason": "not_utf8", "detail": ""});
    let (data, diagnostics) = read(Some(b"\xFF"), b"\xFF", &DataLimits::default());
    assert!(data.is_none());
    assert_eq!(
        diagnostics,
        json!([
            invalid(
                "definitions_invalid",
                "the definitions are not UTF-8",
                args.clone()
            ),
            invalid("params_invalid", "the params are not UTF-8", args),
        ])
    );
}

#[test]
fn params_that_are_not_an_object_are_refused() {
    for params in ["[1]", "1", "text", "true"] {
        assert_eq!(
            refused_params(params, &DataLimits::default()),
            json!([invalid(
                "params_invalid",
                "the params are not an object of keys and values",
                json!({"key": "", "reason": "not_object", "detail": ""}),
            )]),
            "{params}"
        );
    }
}

#[test]
fn the_problems_of_both_documents_are_reported_the_definitions_first() {
    let (data, diagnostics) = read(
        Some(UNKNOWN_KEY.as_bytes()),
        TWICE.as_bytes(),
        &DataLimits::default(),
    );
    assert!(data.is_none());
    assert_eq!(diagnostics, json!([unknown_key(), twice()]));
}

#[test]
fn params_that_can_be_read_are_not_returned_without_their_definitions() {
    let (data, diagnostics) = read(Some(b"type: array"), b"{}", &DataLimits::default());
    assert!(data.is_none());
    assert_eq!(diagnostics.as_array().unwrap().len(), 1);
}

#[test]
fn a_key_longer_than_1024_characters_with_its_quotes_is_malformed() {
    let plain = |length| format!("{}: 1\n", "k".repeat(length));
    let json = |length| format!("{{\"{}\": 1}}", "k".repeat(length));
    for (length, params, read_back) in [
        (1_024, plain(1_024), true),
        (1_025, plain(1_025), false),
        (1_022, json(1_022), true),
        (1_023, json(1_023), false),
    ] {
        let (data, diagnostics) = read(None, params.as_bytes(), &DataLimits::default());
        assert_eq!(data.is_some(), read_back, "{length}: {diagnostics}");
        if !read_back {
            assert_eq!(diagnostics[0]["args"]["reason"], "malformed");
        }
    }
}
