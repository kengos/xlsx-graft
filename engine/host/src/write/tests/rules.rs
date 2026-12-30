//! The ops of data validations and conditional formats (`dataValidation`,
//! `conditionalFormat`, `removeDataValidation` and `removeConditionalFormat`)
//! end to end through the public functions: each fault is compared as the
//! whole report of the session (`ok`, and of every diagnostic its code, its
//! args, and the line and the pointer of its location) with a JSON literal
//! written in the test. A data validation is compared as the worksheet part
//! of the saved workbook; a conditional format is not written yet, so its
//! session saves the workbook it would save without the op.

use crate::support::{main_rels, played, rel_of, rels, zip};
use serde_json::{Value, json};

mod followed;
mod format;
mod limits;
mod refused;
mod remove;
mod removed;
mod sessions;
mod spools;
mod validation;
mod written;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CREATE: &str = r#"{"op":"create"}"#;
const ADD: &str = r#"{"op":"addSheet","name":"S"}"#;
const OPEN: &str = r#"{"op":"open"}"#;
const SAVE: &str = r#"{"op":"save"}"#;

/// An opened workbook of the worksheet `Data` and the chartsheet `Chart`.
fn workbook() -> Vec<u8> {
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/><sheet name="Chart" sheetId="2" r:id="rId2"/></sheets></workbook>"#
    );
    let kind = |name: &str| format!("{R}/{name}");
    let book_rels = rels(&format!(
        "{}{}",
        rel_of("rId1", &kind("worksheet"), "worksheets/sheet1.xml"),
        rel_of("rId2", &kind("chartsheet"), "chartsheets/sheet2.xml"),
    ));
    let part = |name: &str, kind: &str| {
        format!(
            r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.{kind}+xml"/>"#
        )
    };
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{}{}</Types>"#,
        part("xl/workbook.xml", "sheet.main"),
        part("xl/worksheets/sheet1.xml", "worksheet"),
        part("xl/chartsheets/sheet2.xml", "chartsheet"),
    );
    let data = format!(
        r#"<worksheet xmlns="{NS}"><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData></worksheet>"#
    );
    let chart = format!(
        r#"<chartsheet xmlns="{NS}"><sheetViews><sheetView workbookViewId="0"/></sheetViews></chartsheet>"#
    );
    zip(&[
        ("[Content_Types].xml", &types),
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", &book),
        ("xl/_rels/workbook.xml.rels", &book_rels),
        ("xl/worksheets/sheet1.xml", &data),
        ("xl/chartsheets/sheet2.xml", &chart),
    ])
}

/// The result and the workbook of the session `lines` over `input`.
fn run(lines: &[&str], input: Option<&[u8]>) -> (Value, Option<Vec<u8>>) {
    played(&(lines.join("\n") + "\n"), input)
}

/// What the session `lines` over `input` reports, as far as these tests
/// compare it: `ok` and, of every diagnostic, its code, its args, and the line
/// and the pointer of its location. A session that is not `ok` writes no
/// workbook, and a session that is `ok` writes one.
fn found(lines: &[&str], input: Option<&[u8]>) -> Value {
    let (report, bytes) = run(lines, input);
    assert_eq!(bytes.is_some(), report["ok"] == true, "{report}");
    let diagnostics: Vec<Value> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|found| {
            super::page_rows::assert_allowed(found);
            let location = &found["location"];
            json!({
                "code": found["code"],
                "args": found["args"],
                "location": {"line": location["line"], "pointer": location["pointer"]},
            })
        })
        .collect();
    json!({"ok": report["ok"], "diagnostics": diagnostics})
}

/// What the op `op`, as the third line of a created workbook that has the
/// sheet `S`, reports.
fn created(op: &str) -> Value {
    found(&[CREATE, ADD, op, SAVE], None)
}

/// The JSON `text` of an expected report, which is written in the test as a
/// literal: `{"ok": ..., "diagnostics": [...]}`.
fn report(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Asserts that each op of `cases` reports as the literal beside it says, when
/// it is the third line of a created workbook that has the sheet `S`.
fn assert_faults(cases: &[(String, &str)]) {
    for (op, expected) in cases {
        assert_eq!(created(op), report(expected), "{op}");
    }
}

/// Asserts that the session `lines` over `input` reports as the literal
/// `expected` says.
fn assert_report(lines: &[&str], input: Option<&[u8]>, expected: &str) {
    assert_eq!(found(lines, input), report(expected));
}
