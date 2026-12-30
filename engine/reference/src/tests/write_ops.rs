//! Tests for the pages that describe the ops of a write session
//! (`write-ops`, `write-ops-workbook`, `write-ops-content`,
//! `write-ops-cell-rules` and `write-ops-schema`): the ops of the Schema, of the table of `write-ops`
//! and of the `## <op>` sections are the same, the keys of each op in the
//! Schema are the keys of its section's table, and the Schema names its
//! draft and its page.

use super::diagnostics::{Section, sections};
use crate::{page, pages};
use serde_json::Value;
use std::collections::BTreeSet;

/// The pages with `## <op>` sections, in the order of the table's `Page`
/// column.
const SECTION_PAGES: [&str; 4] = [
    "write-ops",
    "write-ops-workbook",
    "write-ops-content",
    "write-ops-cell-rules",
];

/// Every op a write session reads, in byte order.
const OPS: [&str; 27] = [
    "activateSheet",
    "addSheet",
    "appendRows",
    "cell",
    "columnWidth",
    "conditionalFormat",
    "create",
    "dataValidation",
    "deleteSheet",
    "freezePanes",
    "merge",
    "moveSheet",
    "open",
    "protectSheet",
    "removeConditionalFormat",
    "removeDataValidation",
    "removeDefinedName",
    "renameSheet",
    "replaceRows",
    "rowHeight",
    "rows",
    "save",
    "setDefinedName",
    "setSheetState",
    "style",
    "unmerge",
    "unprotectSheet",
];

/// The JSON Schema page, read.
fn schema() -> Value {
    let page = page("xlsx-graft://reference/write-ops-schema").expect("the Schema page");
    serde_json::from_str(page.body()).expect("the Schema page is JSON")
}

/// The definition the `$ref` of `node` names, or `node` itself when it has no `$ref`.
fn resolved<'a>(schema: &'a Value, node: &'a Value) -> &'a Value {
    match node.get("$ref").and_then(Value::as_str) {
        Some(target) => schema
            .pointer(target.strip_prefix('#').expect("a $ref inside the file"))
            .expect("a $ref that names a definition"),
        None => node,
    }
}

/// The keys of the `properties` of `node`, of each schema in its `allOf`, and
/// of the schema its `$ref` names.
fn property_keys(schema: &Value, node: &Value, into: &mut BTreeSet<String>) {
    if let Some(properties) = node.get("properties").and_then(Value::as_object) {
        into.extend(properties.keys().cloned());
    }
    for part in node
        .get("allOf")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        property_keys(schema, part, into);
    }
    if node.get("$ref").is_some() {
        property_keys(schema, resolved(schema, node), into);
    }
}

/// For each op, the keys the Schema gives it: the `then` of the `if` whose
/// `properties.op.const` is the op's name.
fn schema_ops(schema: &Value) -> Vec<(String, BTreeSet<String>)> {
    let branches = schema["allOf"].as_array().expect("the Schema's allOf");
    branches
        .iter()
        .map(|branch| {
            let name = branch["if"]["properties"]["op"]["const"]
                .as_str()
                .expect("an if on the op's name")
                .to_string();
            let mut keys = BTreeSet::new();
            property_keys(schema, &branch["then"], &mut keys);
            (name, keys)
        })
        .collect()
}

/// The `## <op>` sections of the four pages.
fn op_sections() -> Vec<Section> {
    sections(|name| SECTION_PAGES.contains(&name))
}

/// The cells of the rows of the table in `lines`, each row's first column
/// with its backticks removed. A line that does not start with a backtick in
/// its first column (the header, the separator) is skipped.
fn first_column(lines: impl Iterator<Item = &'static str>) -> Vec<String> {
    lines
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|rest| rest.split_once('`'))
        .map(|(key, _)| key.to_string())
        .collect()
}

/// The lines of `write-ops` before its first `## ` heading: the table of
/// every op.
fn table_lines() -> Vec<&'static str> {
    let body = page("xlsx-graft://reference/write-ops")
        .expect("the write-ops page")
        .body();
    body.lines()
        .take_while(|line| !line.starts_with("## "))
        .collect()
}

#[test]
fn the_schema_declares_draft_2020_12_and_the_uri_of_its_page() {
    let schema = schema();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(schema["$id"], "xlsx-graft://reference/write-ops-schema");
    let page = page("xlsx-graft://reference/write-ops-schema").expect("the Schema page");
    assert_eq!(page.title(), schema["title"].as_str().unwrap());
    assert_eq!(page.summary(), schema["description"].as_str().unwrap());
    assert!(page.tools().is_empty());
}

#[test]
fn the_ops_of_the_schema_the_table_and_the_sections_are_the_same() {
    let expected: BTreeSet<String> = OPS.iter().map(ToString::to_string).collect();
    let schema = schema();
    let in_schema: Vec<String> = schema_ops(&schema)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        in_schema.len(),
        expected.len(),
        "the Schema branches on an op twice: {in_schema:?}"
    );
    assert_eq!(in_schema.into_iter().collect::<BTreeSet<_>>(), expected);
    let enumerated: BTreeSet<String> = schema["properties"]["op"]["enum"]
        .as_array()
        .expect("the op's enum")
        .iter()
        .map(|name| name.as_str().unwrap().to_string())
        .collect();
    assert_eq!(enumerated, expected, "the enum of `op` in the Schema");
    let in_table = first_column(table_lines().into_iter());
    assert_eq!(
        in_table.iter().cloned().collect::<BTreeSet<_>>(),
        expected,
        "the Op column of the table of write-ops"
    );
    assert_eq!(in_table.len(), expected.len(), "an op twice in the table");
    let headings: Vec<String> = op_sections().into_iter().map(|s| s.heading).collect();
    assert_eq!(
        headings.iter().cloned().collect::<BTreeSet<_>>(),
        expected,
        "the `## <op>` headings of the four pages"
    );
    assert_eq!(headings.len(), expected.len(), "an op with two sections");
}

#[test]
fn the_table_gives_each_op_a_session_and_the_pages_that_describe_it() {
    let table: Vec<&str> = table_lines()
        .into_iter()
        .filter(|line| line.starts_with("| `"))
        .collect();
    assert_eq!(table.len(), OPS.len());
    let sections = op_sections();
    for line in table {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // A line starts and ends with `|`, so the cells are cells[1..=3].
        let (op, session, listed) = (cells[1].trim_matches('`'), cells[2], cells[3]);
        assert!(
            ["create", "open", "either"].contains(&session),
            "the Session of {op} is {session:?}"
        );
        let named: Vec<&str> = listed
            .split(',')
            .map(|p| p.trim().trim_matches('`'))
            .collect();
        for name in &named {
            assert!(
                pages().iter().any(|p| p.name() == *name),
                "the Page column of {op} names {name}, which is no page"
            );
        }
        let section = sections
            .iter()
            .find(|s| s.heading == op)
            .expect("a section");
        assert!(
            named.contains(&section.page),
            "{op} is described in {} but the table names {named:?}",
            section.page
        );
        if ["rows", "appendRows", "replaceRows", "cell"].contains(&op) {
            assert_eq!(listed, "`write-ops-content`, `rows-json`", "{op}");
        }
    }
}

#[test]
fn the_keys_of_each_op_in_the_schema_are_the_first_column_of_its_section() {
    let schema = schema();
    let sections = op_sections();
    for (op, keys) in schema_ops(&schema) {
        let section = sections
            .iter()
            .find(|s| s.heading == op)
            .expect("a section");
        let table = first_column(section.lines.iter().copied());
        assert_eq!(
            table.iter().cloned().collect::<BTreeSet<_>>(),
            keys,
            "the keys of {op}: the first column of the table of its section in pages/{}.md, \
             against the properties of the Schema",
            section.page
        );
        assert_eq!(table.len(), keys.len(), "a key twice in the table of {op}");
    }
}

#[test]
fn a_write_ops_page_has_no_json_fence_because_the_mcp_examples_run_one() {
    for name in SECTION_PAGES.iter().copied().chain(["rows-json"]) {
        let body = page(&format!("xlsx-graft://reference/{name}"))
            .unwrap()
            .body();
        assert!(
            !body.lines().any(|line| line.trim().starts_with("```json")),
            "pages/{name}.md has a ```json fence; the MCP server's example test runs it as a request"
        );
    }
}

#[test]
fn the_four_section_pages_and_rows_json_are_markdown_without_tools() {
    for name in SECTION_PAGES.iter().copied().chain(["rows-json"]) {
        let page = page(&format!("xlsx-graft://reference/{name}")).unwrap();
        assert!(page.tools().is_empty(), "{name}");
        assert_eq!(page.mime_type(), "text/markdown", "{name}");
    }
}
