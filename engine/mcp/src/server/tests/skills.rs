//! `skills/list` and `skills/get`: the entry of the one skill, with the digest
//! and size of each file computed from the text `resources/read` returns, and
//! the errors for a `uri` that is not the URI of a skill's `SKILL.md` and for a
//! request without a string `uri`.

use super::{answer, cached, failure, meta, success, talk};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::fmt::Write as _;

const URI: &str = "skill://xlsx-graft/SKILL.md";

/// The file `uri` of the skill, with the digest and size computed from the
/// text `resources/read` returns for the same `uri`.
fn file(uri: &str) -> Value {
    let read = answer("resources/read", &json!({ "uri": uri }));
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    let mut digest = String::from("sha256:");
    for byte in Sha256::digest(text.as_bytes()) {
        write!(digest, "{byte:02x}").unwrap();
    }
    json!({ "uri": uri, "digest": digest, "size": text.len() })
}

/// The entry of the skill.
fn entry() -> Value {
    json!({
        "uri": URI,
        "frontmatter": {
            "name": "xlsx-graft",
            "description": "Read, inspect and verify Excel workbooks (.xlsx, .xlsm) with the xlsx-graft MCP server, and write them with the xlsx-graft command line. Use it when a task looks inside a workbook, lists its sheets, defined names or cells, checks it for problems or for the Excel versions it must open in, or adds or changes rows and cells. The MCP server has no tool that writes; the skill says how to write with the CLI, or when to stop and tell the user.",
        },
        "resources": [
            file(URI),
            file("skill://xlsx-graft/references/guide-reading.md"),
            file("skill://xlsx-graft/references/guide-verifying.md"),
            file("skill://xlsx-graft/references/guide-writing.md"),
        ],
    })
}

#[test]
fn skills_list_answers_the_skill_with_its_files() {
    let result = json!({ "skills": [entry()] });
    assert_eq!(answer("skills/list", &json!({})), success(&result));
    assert_eq!(
        answer("skills/list", &json!({ "_meta": meta() })),
        success(&cached(result))
    );
}

#[test]
fn skills_get_answers_the_entry_of_the_skill() {
    let result = json!({ "skill": entry() });
    assert_eq!(
        answer("skills/get", &json!({ "uri": URI })),
        success(&result)
    );
    assert_eq!(
        answer("skills/get", &json!({ "_meta": meta(), "uri": URI })),
        success(&cached(result))
    );
}

#[test]
fn a_uri_that_is_not_the_skill_md_of_a_skill_is_skill_not_found() {
    let long = format!("skill://{}/SKILL.md", "a".repeat(10_000));
    for uri in [
        // A file of the skill that is not `SKILL.md`.
        "skill://xlsx-graft/references/guide-reading.md",
        "skill://nope/SKILL.md",
        "SKILL://xlsx-graft/SKILL.md",
        long.as_str(),
    ] {
        for params in [
            json!({ "uri": uri }),
            json!({ "_meta": meta(), "uri": uri }),
        ] {
            assert_eq!(
                answer("skills/get", &params),
                failure(-32602, "skill not found"),
                "{params}"
            );
        }
    }
}

#[test]
fn a_get_without_a_string_uri_is_invalid_params() {
    let expected = failure(-32602, "skills/get needs a string `uri`");
    for params in [
        Value::Null,
        json!({}),
        json!({ "uri": 1 }),
        json!({ "_meta": meta() }),
        json!({ "_meta": meta(), "uri": 1 }),
    ] {
        assert_eq!(answer("skills/get", &params), expected, "{params}");
    }
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "skills/get" });
    assert_eq!(talk(&request.to_string()), [expected]);
}
