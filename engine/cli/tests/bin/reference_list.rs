//! `reference` without a page: the list of the reference pages, in JSON (the
//! value the MCP server's `list_reference` gives) and in text. The expected
//! values are written out here, not read from the reference crate.

use crate::{printed, run, stderr, stdout};
use serde_json::{Value, json};

const HOW_TO_READ: &str = r#"Before you start a task, read its guide page: guide-reading to read a workbook, guide-verifying to verify one, guide-writing to write one. A page whose `tools` is not empty is markdown about the tools named in that page's `tools` in this list: how to call each one, with an example call, and what the call returns. Read the page of a tool before calling it. Fetch a page with get_reference, passing its `uri`. Each tool's description in tools/list ends with the `uri` of its page. A page whose `tools` is empty is one of four kinds. A guide page (`guide-*`) gives the steps of one task and names the pages to read for it. A diagnostics page (`diagnostics-*`) explains diagnostic codes: it has one `## <code>` section per code, and its `summary` says which codes it holds (a name ending in `*` stands for every code that starts with it). A write ops page (`write-ops*` and `rows-json`) describes the ops of a write session and how the cells of rows are written; the pages `write-ops`, `write-ops-workbook`, `write-ops-content`, `write-ops-tables` and `write-ops-links` have one `## <op>` section per op. A JSON Schema page has a name that ends with `-schema` and the `mimeType` `application/schema+json`, and its text is the Schema itself. The `mimeType` says how to read a page's text (`text/markdown` for the other pages); its values may grow, and a value you do not know is a kind of page you do not know."#;

/// Every page: name, title, summary, tools and mimeType, as the reference pages declare them.
fn expected_pages() -> Value {
    let mut pages = json!([
        {
            "uri": "xlsx-graft://reference/describe-function",
            "title": r#"describe_function"#,
            "summary": r#"Look up one worksheet function in the compatibility table verify uses, to see which applications and versions support it, what it needs and whether it is safe."#,
            "tools": ["describe_function"],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/describe-sheet",
            "title": r#"describe_sheet"#,
            "summary": r#"Show the cells of one sheet of a workbook, with their cached values and types, to see what a sheet holds."#,
            "tools": ["describe_sheet"],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/diagnostics-content",
            "title": r#"Diagnostics: denied parts, formulas and functions"#,
            "summary": r#"The diagnostic codes `part_denied`, `part_forbidden`, `formula_*`, `defined_names_too_many` and `function_*`, for denied parts, formulas and functions, one section per code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/diagnostics-data",
            "title": r#"Diagnostics: the data of a template"#,
            "summary": r#"The diagnostic codes `definitions_*` and `params_*`, for the two documents that a template takes its data from (definitions.yml and params.json) when one cannot be read or is over a limit, one section per code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/diagnostics-host",
            "title": r#"Diagnostics: the policy, the rules and the result"#,
            "summary": r#"The diagnostic codes `diagnostics_truncated`, `target_invalid`, `policy_invalid` and `rules_invalid`, for the result and for a policy or rules that are not valid, one section per code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/diagnostics-package",
            "title": r#"Diagnostics: XML, parts and relationships"#,
            "summary": r#"The diagnostic codes `xml_*`, `part_name_*`, `content_types_*`, `content_type_*`, `part_content_type_*`, `relationships_*`, `relationship_*`, `main_document_missing` and `part_unreferenced`, for XML, parts and relationships, one section per code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/diagnostics-targets",
            "title": r#"Diagnostics: target applications"#,
            "summary": r#"The diagnostic codes `target_function_unsupported`, `target_feature_unsupported` and `best_effort_*`, for functions and features that a target application lacks, one section per code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/diagnostics-workbook",
            "title": r#"Diagnostics: sheets, names, tables, cells and styles"#,
            "summary": r#"The diagnostic codes `shared_strings_*`, `shared_string_*`, `cell_formats_too_many`, `cell_reference_invalid`, `cell_order_invalid`, `cell_style_missing`, `number_formats_too_many`, `sheet_*`, `defined_name_*`, `table_*`, `row_*`, `column_style_missing`, `merged_cells_*` and `inline_string_too_long`, for sheets, names, tables, cells and styles, one section per code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/diagnostics-write",
            "title": r#"Diagnostics: writing a package and the ops of a write session"#,
            "summary": r#"The diagnostic codes `write_entry_unreadable`, for a workbook that is edited and cannot be written because a zip entry of it cannot be read, `op_invalid`, for an op of a write session that is not valid, `op_refused`, for an op the workbook refuses, and `cell_truncated`, for a string of a cell that was cut, one section per code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/diagnostics-zip",
            "title": r#"Diagnostics: the zip container"#,
            "summary": r#"The diagnostic codes `not_a_zip`, `ole_compound_file`, `zip_*` and `entry_name_*`, for the zip container of the file, one section per code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/guide-reading",
            "title": r#"Reading a workbook"#,
            "summary": r#"The steps to see what a workbook holds with tree, describe_sheet and describe_function, and what their results leave out."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/guide-verifying",
            "title": r#"Verifying a workbook"#,
            "summary": r#"The steps to check a workbook with verify, read each diagnostic by its code and find the page that explains the code."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/guide-writing",
            "title": r#"Writing a workbook"#,
            "summary": r#"The steps to write or change a workbook with the xlsx-graft CLI, which the MCP server has no tool for, and the checks before and after."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/reference",
            "title": r#"Reading the reference"#,
            "summary": r#"How to list the reference pages and fetch one by its URI."#,
            "tools": ["list_reference", "get_reference"],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/rows-json",
            "title": r#"Rows and cells as JSON"#,
            "summary": r#"How the cells of a rows, appendRows, replaceRows or cell op are written - the columns, the types of plain values, tagged cells, formulas and cell formats."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/tree",
            "title": r#"tree"#,
            "summary": r#"List the parts of a workbook and the relationships between them, to see what the workbook holds and what refers to what."#,
            "tools": ["tree"],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/verify",
            "title": r#"verify"#,
            "summary": r#"Check a workbook against the server's policy and the call's targets, and get the diagnostics that make it fail."#,
            "tools": ["verify"],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/version",
            "title": r#"version"#,
            "summary": r#"The version of the xlsx-graft engine the server was built from."#,
            "tools": ["version"],
            "mimeType": "text/markdown"
        },
    ]);
    if let (Some(pages), Value::Array(last)) = (pages.as_array_mut(), expected_write_ops_pages()) {
        pages.extend(last);
    }
    pages
}

/// The pages `write-ops*`, the last ones of the list.
fn expected_write_ops_pages() -> Value {
    json!([
        {
            "uri": "xlsx-graft://reference/write-ops",
            "title": r#"The ops of a write session"#,
            "summary": r#"The ops a write session reads as NDJSON to make or edit a workbook: a table of every op and the page that describes it, the session ops create, open and save, and an example session."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/write-ops-content",
            "title": r#"Write ops for the content of a sheet"#,
            "summary": r#"The write ops that write the content of the one sheet their `sheet` names - rows, appendRows, replaceRows, cell, merge, unmerge, columnWidth, rowHeight, freezePanes, protectSheet and unprotectSheet."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/write-ops-links",
            "title": r#"Write ops for links and notes"#,
            "summary": r#"The write ops for links and notes - hyperlink, which adds a link to a URL, to cells of the workbook or to a defined name to a cell or a range of the sheet its `sheet` names, or replaces the link that is there, and note, which adds a note to a cell or replaces the text of the one that is there."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/write-ops-schema",
            "title": r#"JSON Schema of the ops of a write session"#,
            "summary": r#"The JSON Schema of one line of the NDJSON ops of a write session: validate each line against the top level of this Schema. The standard output of `xlsx-graft reference write-ops-schema` is this Schema as it is. The names under $defs are not part of the contract; the contract is the result of validating one line against the top level. Each op is described in the pages write-ops, write-ops-workbook, write-ops-content, write-ops-tables and write-ops-links, and the cells of rows in rows-json."#,
            "tools": [],
            "mimeType": "application/schema+json"
        },
        {
            "uri": "xlsx-graft://reference/write-ops-tables",
            "title": r#"Write ops for tables and filters"#,
            "summary": r#"The write ops for a table and for the filter of a sheet - addTable, which adds a table with its header row to the sheet its `sheet` names, and autoFilter, which gives that sheet the filter buttons of a range or removes them - and what the ops that write rows do to a table the workbook had."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
        {
            "uri": "xlsx-graft://reference/write-ops-workbook",
            "title": r#"Write ops for the sheets, defined names and styles of a workbook"#,
            "summary": r#"The write ops that change the sheets of the workbook, its defined names and the styles a session declares - addSheet, renameSheet, deleteSheet, moveSheet, setSheetState, activateSheet, setDefinedName, removeDefinedName and style."#,
            "tools": [],
            "mimeType": "text/markdown"
        },
    ])
}

const LIST_TEXT: &str = r#"describe-function     describe_function
    Look up one worksheet function in the compatibility table verify uses, to see which applications and versions support it, what it needs and whether it is safe.
describe-sheet        describe_sheet
    Show the cells of one sheet of a workbook, with their cached values and types, to see what a sheet holds.
diagnostics-content   Diagnostics: denied parts, formulas and functions
    The diagnostic codes `part_denied`, `part_forbidden`, `formula_*`, `defined_names_too_many` and `function_*`, for denied parts, formulas and functions, one section per code.
diagnostics-data      Diagnostics: the data of a template
    The diagnostic codes `definitions_*` and `params_*`, for the two documents that a template takes its data from (definitions.yml and params.json) when one cannot be read or is over a limit, one section per code.
diagnostics-host      Diagnostics: the policy, the rules and the result
    The diagnostic codes `diagnostics_truncated`, `target_invalid`, `policy_invalid` and `rules_invalid`, for the result and for a policy or rules that are not valid, one section per code.
diagnostics-package   Diagnostics: XML, parts and relationships
    The diagnostic codes `xml_*`, `part_name_*`, `content_types_*`, `content_type_*`, `part_content_type_*`, `relationships_*`, `relationship_*`, `main_document_missing` and `part_unreferenced`, for XML, parts and relationships, one section per code.
diagnostics-targets   Diagnostics: target applications
    The diagnostic codes `target_function_unsupported`, `target_feature_unsupported` and `best_effort_*`, for functions and features that a target application lacks, one section per code.
diagnostics-workbook  Diagnostics: sheets, names, tables, cells and styles
    The diagnostic codes `shared_strings_*`, `shared_string_*`, `cell_formats_too_many`, `cell_reference_invalid`, `cell_order_invalid`, `cell_style_missing`, `number_formats_too_many`, `sheet_*`, `defined_name_*`, `table_*`, `row_*`, `column_style_missing`, `merged_cells_*` and `inline_string_too_long`, for sheets, names, tables, cells and styles, one section per code.
diagnostics-write     Diagnostics: writing a package and the ops of a write session
    The diagnostic codes `write_entry_unreadable`, for a workbook that is edited and cannot be written because a zip entry of it cannot be read, `op_invalid`, for an op of a write session that is not valid, `op_refused`, for an op the workbook refuses, and `cell_truncated`, for a string of a cell that was cut, one section per code.
diagnostics-zip       Diagnostics: the zip container
    The diagnostic codes `not_a_zip`, `ole_compound_file`, `zip_*` and `entry_name_*`, for the zip container of the file, one section per code.
guide-reading         Reading a workbook
    The steps to see what a workbook holds with tree, describe_sheet and describe_function, and what their results leave out.
guide-verifying       Verifying a workbook
    The steps to check a workbook with verify, read each diagnostic by its code and find the page that explains the code.
guide-writing         Writing a workbook
    The steps to write or change a workbook with the xlsx-graft CLI, which the MCP server has no tool for, and the checks before and after.
reference             Reading the reference
    How to list the reference pages and fetch one by its URI.
rows-json             Rows and cells as JSON
    How the cells of a rows, appendRows, replaceRows or cell op are written - the columns, the types of plain values, tagged cells, formulas and cell formats.
tree                  tree
    List the parts of a workbook and the relationships between them, to see what the workbook holds and what refers to what.
verify                verify
    Check a workbook against the server's policy and the call's targets, and get the diagnostics that make it fail.
version               version
    The version of the xlsx-graft engine the server was built from.
write-ops             The ops of a write session
    The ops a write session reads as NDJSON to make or edit a workbook: a table of every op and the page that describes it, the session ops create, open and save, and an example session.
write-ops-content     Write ops for the content of a sheet
    The write ops that write the content of the one sheet their `sheet` names - rows, appendRows, replaceRows, cell, merge, unmerge, columnWidth, rowHeight, freezePanes, protectSheet and unprotectSheet.
write-ops-links       Write ops for links and notes
    The write ops for links and notes - hyperlink, which adds a link to a URL, to cells of the workbook or to a defined name to a cell or a range of the sheet its `sheet` names, or replaces the link that is there, and note, which adds a note to a cell or replaces the text of the one that is there.
write-ops-schema      JSON Schema of the ops of a write session
    The JSON Schema of one line of the NDJSON ops of a write session: validate each line against the top level of this Schema. The standard output of `xlsx-graft reference write-ops-schema` is this Schema as it is. The names under $defs are not part of the contract; the contract is the result of validating one line against the top level. Each op is described in the pages write-ops, write-ops-workbook, write-ops-content, write-ops-tables and write-ops-links, and the cells of rows in rows-json.
write-ops-tables      Write ops for tables and filters
    The write ops for a table and for the filter of a sheet - addTable, which adds a table with its header row to the sheet its `sheet` names, and autoFilter, which gives that sheet the filter buttons of a range or removes them - and what the ops that write rows do to a table the workbook had.
write-ops-workbook    Write ops for the sheets, defined names and styles of a workbook
    The write ops that change the sheets of the workbook, its defined names and the styles a session declares - addSheet, renameSheet, deleteSheet, moveSheet, setSheetState, activateSheet, setDefinedName, removeDefinedName and style.

Print a page: xlsx-graft reference PAGE
"#;

#[test]
fn json_lists_every_page_and_how_to_read_them_in_one_line() {
    let output = run(&["reference", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    assert_eq!(
        printed(&output),
        json!({ "pages": expected_pages(), "howToRead": HOW_TO_READ })
    );
}

#[test]
fn json_keeps_the_order_of_the_keys() {
    let output = run(&["reference", "--format", "json"]);
    let line = stdout(&output);
    assert!(line.starts_with(r#"{"pages":[{"uri":"xlsx-graft://reference/describe-function","title":"describe_function","summary":"#));
    assert!(line.contains(r#""tools":["describe_function"],"mimeType":"text/markdown"},"#));
    assert!(line.contains(r#","howToRead":"Before you start a task, read"#));
}

#[test]
fn text_prints_two_lines_for_each_page_and_how_to_print_one() {
    let output = run(&["reference"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    assert_eq!(stdout(&output), LIST_TEXT);
}

#[test]
fn the_help_gives_the_json_shapes_and_how_to_read_a_schema() {
    let output = run(&["reference", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = stdout(&output);
    assert!(
        help.contains("Usage: xlsx-graft reference [OPTIONS] [PAGE]"),
        "{help}"
    );
    assert!(help.contains("write-ops-schema"), "{help}");
    assert!(
        help.contains(r#"{"pages": [{"uri": TEXT, "title": TEXT, "summary": TEXT,"#),
        "{help}"
    );
    assert!(
        help.contains(r#"{"uri": TEXT, "title": TEXT, "summary": TEXT, "tools": [TEXT, ...],"#),
        "{help}"
    );
    assert!(help.contains("application/schema+json"), "{help}");
    assert!(
        help.contains("a value you do not know is a kind of page you do not know"),
        "{help}"
    );
    assert!(help.contains("as JSON"), "{help}");
    assert!(help.contains("Exit status: 0"), "{help}");
}

#[test]
fn the_help_of_write_ends_with_a_session_and_names_the_two_pages() {
    let output = run(&["write", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = stdout(&output);
    assert!(
        help.contains(
            r#"The ops are described by `xlsx-graft reference write-ops`, which lists every
op and the page that describes it; their JSON Schema is
`xlsx-graft reference write-ops-schema`.

Examples:
"#
        ),
        "{help}"
    );
    assert!(help.contains(
        r#"{"op":"rows","sheet":"Sheet1","columns":[{"type":"string"},{"type":"number"}],"rows":[{"cells":["a",1]},{"cells":["b",2]}]}"#
    ));
}
