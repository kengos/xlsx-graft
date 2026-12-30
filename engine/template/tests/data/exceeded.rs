//! The documents over a limit: one case for each limit, as whole JSON, with
//! the policy key that decides it and the policy line that raises it.

use super::{read, refused_definitions, refused_params};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::{Limit, LimitSource};
use xlsx_graft_template::DataLimits;

/// A document over its size: `length` bytes under the limit `key`.
fn too_large(document: &str, length: u64, key: &str, limit: Limit) -> Value {
    json!({
        "code": format!("{document}_too_large"),
        "severity": "error",
        "message": format!("the {document} are {length} bytes; the limit is {}", limit.value),
        "args": {"length": length, "limit": limit.value},
        "location": {},
        "decidedBy": decided_by(key, limit),
        "fix": {"in": "policy", "line": format!("{key}: {length}")},
    })
}

/// `limit` under its policy key, as `decidedBy`.
fn decided_by(key: &str, limit: Limit) -> Value {
    let source = match limit.source {
        LimitSource::Default => "default",
        LimitSource::Policy => "policy",
    };
    json!({"kind": "limit", "name": key, "value": limit.value, "source": source})
}

/// What a `*_limit_exceeded` case expects.
struct Exceeded {
    /// `definitions` or `params`.
    document: &'static str,
    /// The `key` in `args`.
    at: &'static str,
    /// The name of the limit.
    exceeded: &'static str,
    detail: &'static str,
    needed: u64,
    /// The policy key and its value.
    key: &'static str,
    limit: Limit,
    /// The line and the column, when the reader knows them.
    place: Option<(u64, u64)>,
}

impl Exceeded {
    fn json(&self) -> Value {
        let mut args = json!({
            "key": self.at,
            "exceeded": self.exceeded,
            "detail": self.detail,
            "needed": self.needed,
            "limit": self.limit.value,
        });
        let place = match self.place {
            Some((line, column)) => {
                args["line"] = json!(line);
                args["column"] = json!(column);
                format!("(line {line}, column {column})")
            }
            None => format!("at `{}`", self.at),
        };
        json!([{
            "code": format!("{}_limit_exceeded", self.document),
            "severity": "error",
            "message": format!("the {} are over a limit {place}: {}", self.document, self.detail),
            "args": args,
            "location": {},
            "decidedBy": decided_by(self.key, self.limit),
            "fix": {"in": "policy", "line": format!("{}: {}", self.key, self.needed)},
        }])
    }
}

/// Definitions with a field `b` in an object field `a`.
const NESTED: &str = "\
type: object
properties:
  a:
    type: object
    properties:
      b: { type: string }
";

#[test]
fn a_document_one_byte_over_the_default_size_is_too_large() {
    let long = " ".repeat(1_048_577);
    let limit = Limit::default_of(1_048_576);
    let (data, diagnostics) = read(
        Some(long.as_bytes()),
        long.as_bytes(),
        &DataLimits::default(),
    );
    assert!(data.is_none());
    assert_eq!(
        diagnostics,
        json!([
            too_large("definitions", 1_048_577, "maxDefinitionsBytes", limit),
            too_large("params", 1_048_577, "maxParamsBytes", limit),
        ])
    );
    assert_eq!(
        diagnostics[1]["fix"]["line"],
        "maxParamsBytes: 1048577".to_owned()
    );
}

#[test]
fn a_document_too_large_is_not_read_even_as_text() {
    let limits = DataLimits {
        max_params_bytes: Limit::policy_of(1),
        ..DataLimits::default()
    };
    let (_, diagnostics) = read(None, b"\xFF\xFF", &limits);
    assert_eq!(
        diagnostics,
        json!([too_large(
            "params",
            2,
            "maxParamsBytes",
            Limit::policy_of(1)
        )])
    );
}

#[test]
fn the_nesting_of_a_document() {
    let limit = Limit::policy_of(2);
    let limits = DataLimits {
        max_input_depth: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "params",
        at: "a[0]",
        exceeded: "depth",
        detail: "the document nests deeper than 2 levels",
        needed: 3,
        key: "maxInputDepth",
        limit,
        place: Some((1, 5)),
    };
    assert_eq!(refused_params("a: [[1]]", &limits), expected.json());
}

#[test]
fn the_values_of_a_document() {
    let limit = Limit::policy_of(3);
    let limits = DataLimits {
        max_input_nodes: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "params",
        at: "",
        exceeded: "nodes",
        detail: "the document holds more than 3 keys, values, lists and mappings in all, aliases expanded at line 1, column 8",
        needed: 4,
        key: "maxInputNodes",
        limit,
        place: Some((1, 8)),
    };
    assert_eq!(refused_params("[1, 2, 3]", &limits), expected.json());
}

#[test]
fn the_values_the_aliases_stand_for() {
    let limit = Limit::policy_of(3);
    let limits = DataLimits {
        max_input_alias_events: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "params",
        at: "",
        exceeded: "alias_events",
        detail: "alias replay limit exceeded: total_replayed_events=4 > 3 at line 1, column 12 (defined at line 1, column 7) (used at line 2, column 4)",
        needed: 4,
        key: "maxInputAliasEvents",
        limit,
        place: Some((2, 4)),
    };
    assert_eq!(
        refused_params("a: &x [1, 2]\nb: *x\n", &limits),
        expected.json()
    );
}

/// The number in the words of the reader is twice the limit: that many
/// values may be under the anchors.
#[test]
fn the_values_under_the_anchors() {
    let limit = Limit::policy_of(2);
    let limits = DataLimits {
        max_input_alias_events: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "params",
        at: "",
        exceeded: "anchored_values",
        detail: "the anchors (&name) of the document hold more than 4 values in all; anchor less content, or remove the anchors that no alias uses at line 1, column 17",
        needed: 3,
        key: "maxInputAliasEvents",
        limit,
        place: Some((1, 17)),
    };
    assert_eq!(
        refused_params("a: &x [1, 2, 3, 4]\n", &limits),
        expected.json()
    );
}

/// The text of a document inside its size: `\L` is two bytes as written and
/// three as text. The key that decides it is the size of that document.
#[test]
fn the_text_of_a_document() {
    let limit = Limit::policy_of(8);
    let limits = DataLimits {
        max_definitions_bytes: limit,
        max_params_bytes: Limit::policy_of(9),
        ..DataLimits::default()
    };
    let expected = |document, key| Exceeded {
        document,
        at: "",
        exceeded: "text_bytes",
        detail: "the text of the document, aliases expanded, is over 8 bytes in all at line 1, column 1",
        needed: 9,
        key,
        limit,
        place: Some((1, 1)),
    };
    let text = r#""\L\L\L""#;
    assert_eq!(
        refused_definitions(text, &limits),
        expected("definitions", "maxDefinitionsBytes").json()
    );
    let limits = DataLimits {
        max_params_bytes: limit,
        ..DataLimits::default()
    };
    assert_eq!(
        refused_params(text, &limits),
        expected("params", "maxParamsBytes").json()
    );
}

#[test]
fn the_text_under_the_anchors() {
    let limit = Limit::policy_of(40);
    let limits = DataLimits {
        max_params_bytes: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "params",
        at: "",
        exceeded: "anchored_text_bytes",
        detail: "the text under the anchors (&name) of the document is over 40 bytes in all at line 3, column 10",
        needed: 41,
        key: "maxParamsBytes",
        limit,
        place: Some((3, 10)),
    };
    let text = "a: &a\n  - &b\n    - &c \"\\L\\L\\L\\L\\L\\L\\L\"\n";
    assert_eq!(refused_params(text, &limits), expected.json());
}

#[test]
fn the_nesting_of_the_fields() {
    let limit = Limit::policy_of(1);
    let limits = DataLimits {
        max_schema_depth: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "definitions",
        at: "properties.a.properties.b",
        exceeded: "schema_depth",
        detail: "schema nests deeper than 1 levels",
        needed: 2,
        key: "maxSchemaDepth",
        limit,
        place: None,
    };
    assert_eq!(refused_definitions(NESTED, &limits), expected.json());
}

#[test]
fn the_number_of_the_fields() {
    let limit = Limit::policy_of(1);
    let limits = DataLimits {
        max_schema_nodes: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "definitions",
        at: "properties.a.properties.b",
        exceeded: "schema_nodes",
        detail: "definitions declare more than 1 schema nodes",
        needed: 2,
        key: "maxSchemaNodes",
        limit,
        place: None,
    };
    assert_eq!(refused_definitions(NESTED, &limits), expected.json());
}

/// The reader counts the whole list, so `needed` is what the list has.
#[test]
fn the_values_of_an_enum() {
    let limit = Limit::policy_of(2);
    let limits = DataLimits {
        max_schema_enum_values: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "definitions",
        at: "properties.size",
        exceeded: "enum_values",
        detail: "`enum` lists more than 2 values",
        needed: 5,
        key: "maxSchemaEnumValues",
        limit,
        place: None,
    };
    let definitions =
        "type: object\nproperties:\n  size: { type: string, enum: [XS, S, M, L, XL] }\n";
    assert_eq!(refused_definitions(definitions, &limits), expected.json());
}

#[test]
fn the_formats_of_a_field() {
    let limit = Limit::policy_of(1);
    let limits = DataLimits {
        max_schema_display_formats: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "definitions",
        at: "properties.total",
        exceeded: "display_formats",
        detail: "`displayFormats` lists more than 1 formats",
        needed: 3,
        key: "maxSchemaDisplayFormats",
        limit,
        place: None,
    };
    let definitions = "type: object\nproperties:\n  total: { type: number, displayFormats: [{ id: a }, { id: b }, { id: c }] }\n";
    assert_eq!(refused_definitions(definitions, &limits), expected.json());
}

#[test]
fn the_path_of_a_field() {
    let limit = Limit::policy_of(2);
    let limits = DataLimits {
        max_schema_key_path_chars: limit,
        ..DataLimits::default()
    };
    let expected = Exceeded {
        document: "definitions",
        at: "properties.a.properties.b",
        exceeded: "key_path",
        detail: "a key path is longer than 2 characters",
        needed: 3,
        key: "maxSchemaKeyPathChars",
        limit,
        place: None,
    };
    assert_eq!(refused_definitions(NESTED, &limits), expected.json());
}
