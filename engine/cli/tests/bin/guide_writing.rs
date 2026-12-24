//! The example session of the page `guide-writing`: every ```` ```ndjson ````
//! block of the page is passed as the standard input of `xlsx-graft write` on
//! `fixtures/chart.xlsx`, whose one sheet `Sheet1` has four rows.

use crate::write::{json, printed, run_with};
use crate::{fixture, run, stderr, stdout};
use serde_json::{Value, json as value};
use std::path::Path;

/// The lines inside each ```` ```ndjson ```` block of the page.
fn ndjson_blocks() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference/pages/guide-writing.md");
    let page = std::fs::read_to_string(path).unwrap();
    page.split("\n```ndjson\n")
        .skip(1)
        .map(|after| {
            let (block, _) = after.split_once("\n```").unwrap();
            format!("{block}\n")
        })
        .collect()
}

#[test]
fn the_example_session_of_guide_writing_appends_two_rows() {
    let blocks = ndjson_blocks();
    assert!(!blocks.is_empty(), "guide-writing has no ndjson block");
    for ops in blocks {
        let folder = tempfile::tempdir().unwrap();
        let out = folder.path().join("out.xlsx");
        let output = run_with(
            &[
                "write",
                &fixture("chart.xlsx"),
                "--output",
                out.to_str().unwrap(),
                "--format",
                "json",
            ],
            &ops,
        );
        assert_eq!(
            printed(&output),
            json(concat!(
                r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
                r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
                r#""diagnostics":[],"carriedDiagnostics":[],"#,
                r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
                r#""sheets":[{"name":"Sheet1","added":false,"firstRow":5,"lastRow":6,"rowsOp":"appendRows"}]}"#,
            ))
        );
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(stderr(&output), "");
        let read = run(&["read", out.to_str().unwrap(), "--format", "json"]);
        assert_eq!(read.status.code(), Some(0));
        let appended: Vec<Value> = stdout(&read)
            .lines()
            .skip(4)
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let row = |number: u32, region: &str, amount: f64| {
            value!({ "row": number, "cells": [
                { "type": "string", "value": region },
                { "type": "number", "value": amount },
            ] })
        };
        assert_eq!(
            appended,
            [
                row(5, "East", 120.0),
                row(6, "West", 95.0),
                value!({
                    "ok": true,
                    "sheet": { "index": 0, "name": "Sheet1" },
                    "rows": 6,
                    "error": null,
                    "diagnostics": [],
                }),
            ]
        );
    }
}
