//! `reference PAGE`: one page's text, in text and in JSON, and a name that is
//! no page.

use crate::{printed, run, stderr, stdout};
use serde_json::json;
use std::path::Path;

/// The text of a markdown page file after its front matter.
fn body_of(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../reference/pages")
        .join(format!("{name}.md"));
    let source = std::fs::read_to_string(path).unwrap();
    let (_, after_first) = source.split_once("---\n").unwrap();
    let (_, body) = after_first.split_once("---\n").unwrap();
    body.trim_start_matches('\n').to_owned()
}

#[test]
fn text_prints_the_body_of_the_page_as_it_is() {
    let output = run(&["reference", "write-ops"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    assert_eq!(stdout(&output), body_of("write-ops"));
    assert!(stdout(&output).starts_with("# The ops of a write session\n"));
}

#[test]
fn json_of_a_markdown_page_has_its_description_and_its_text() {
    let output = run(&["reference", "write-ops", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    assert_eq!(
        printed(&output),
        json!({
            "uri": "xlsx-graft://reference/write-ops",
            "title": "The ops of a write session",
            "summary": "The ops a write session reads as NDJSON to make or edit a workbook: a table of every op and the page that describes it, the session ops create, open and save, and an example session.",
            "tools": [],
            "mimeType": "text/markdown",
            "text": body_of("write-ops"),
        })
    );
    assert!(stdout(&output).starts_with(r#"{"uri":"xlsx-graft://reference/write-ops","title":"The ops of a write session","summary":"#));
}

#[test]
fn json_of_a_page_with_tools_names_them() {
    let output = run(&["reference", "version", "--format", "json"]);
    let value = printed(&output);
    assert_eq!(value["uri"], "xlsx-graft://reference/version");
    assert_eq!(value["tools"], json!(["version"]));
    assert_eq!(value["mimeType"], "text/markdown");
    assert_eq!(value["text"], body_of("version"));
}

#[test]
fn text_of_the_schema_page_is_the_schema_as_json() {
    let output = run(&["reference", "write-ops-schema"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    let schema: serde_json::Value = serde_json::from_str(stdout(&output)).unwrap();
    assert_eq!(schema["$id"], "xlsx-graft://reference/write-ops-schema");
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
}

#[test]
fn json_of_the_schema_page_holds_the_schema_as_a_string() {
    let output = run(&["reference", "write-ops-schema", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    let value = printed(&output);
    assert_eq!(value["uri"], "xlsx-graft://reference/write-ops-schema");
    assert_eq!(value["title"], "JSON Schema of the ops of a write session");
    assert_eq!(value["tools"], json!([]));
    assert_eq!(value["mimeType"], "application/schema+json");
    let text = value["text"].as_str().unwrap();
    assert_eq!(text, stdout(&run(&["reference", "write-ops-schema"])));
    let schema: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(schema["$id"], "xlsx-graft://reference/write-ops-schema");
}

#[test]
fn a_name_that_is_no_page_is_a_usage_error_with_the_names() {
    for args in [
        &["reference", "nope"][..],
        &["reference", "xlsx-graft://reference/write-ops"],
        &["reference", "nope", "--format", "json"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(stdout(&output), "", "{args:?}");
        assert!(
            stderr(&output).contains("possible values"),
            "{}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("write-ops-schema"),
            "{}",
            stderr(&output)
        );
    }
}

#[test]
fn a_second_page_is_a_usage_error() {
    let output = run(&["reference", "version", "tree"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
}
