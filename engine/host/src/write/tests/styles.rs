//! The `style` op of a session end to end: a declared style changes nothing in
//! the workbook, a name is declared once, and a fault of the op is at its place
//! in the line.

use crate::support::{FIXTURES, played};
use serde_json::{Value, json};

const CREATE: &str = r#"{"op":"create"}"#;
const OPEN: &str = r#"{"op":"open"}"#;
const SAVE: &str = r#"{"op":"save"}"#;
const ADD_A: &str = r#"{"op":"addSheet","name":"A"}"#;
const HEAD: &str = r##"{"op":"style","name":"Head","font":{"bold":true,"color":{"theme":1,"tint":0.5}},"fill":{"pattern":"solid","foreground":"#FFFF00"},"border":{"left":{"style":"thin"}},"numberFormat":"0.00","alignment":{"indent":1},"protection":{"locked":false}}"##;

fn run(lines: &[&str], input: Option<&[u8]>) -> (Value, Option<Vec<u8>>) {
    played(&(lines.join("\n") + "\n"), input)
}

/// What the first diagnostic says: code, reason, op, line, pointer and hint.
fn found(lines: &[&str]) -> Value {
    let (report, bytes) = run(lines, None);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    let first = &report["diagnostics"][0];
    json!([
        first["code"],
        first["args"]["reason"],
        first["args"]["op"],
        first["location"]["line"],
        first["location"]["pointer"],
        first["args"]["hint"],
    ])
}

#[test]
fn a_style_is_declared_before_the_first_sheet_and_changes_nothing_in_the_workbook() {
    let (plain, plain_bytes) = run(&[CREATE, ADD_A, SAVE], None);
    let (styled, styled_bytes) = run(
        &[
            CREATE,
            HEAD,
            ADD_A,
            HEAD.replace("Head", "Other").as_str(),
            SAVE,
        ],
        None,
    );
    assert_eq!(plain["ok"], true, "{plain}");
    assert_eq!(styled["ok"], true, "{styled}");
    assert_eq!(styled["sheets"], plain["sheets"]);
    assert_eq!(styled_bytes, plain_bytes);
}

#[test]
fn a_style_declared_in_an_opened_workbook_writes_the_same_bytes_as_a_session_without_it() {
    let input = std::fs::read(format!("{FIXTURES}/table.xlsx")).unwrap();
    let (_, plain) = run(&[OPEN, SAVE], Some(&input));
    let (report, styled) = run(&[OPEN, HEAD, SAVE], Some(&input));
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(styled, plain);
}

#[test]
fn a_name_declared_twice_is_style_name_taken_at_the_second_declaration() {
    assert_eq!(
        found(&[CREATE, HEAD, ADD_A, HEAD, SAVE]),
        json!(["op_invalid", "style_name_taken", "style", 4, "/name", ""])
    );
}

#[test]
fn a_fault_of_a_style_is_at_its_place_in_the_line() {
    let bad = r#"{"op":"style","name":"Bad","font":{"color":"red"}}"#;
    assert_eq!(
        found(&[CREATE, bad, ADD_A, SAVE]),
        json!([
            "op_invalid",
            "not_color",
            "style",
            2,
            "/font/color",
            "#RRGGBB"
        ])
    );
    let unknown = r#"{"op":"style","name":"Bad","fill":{"pattern":"solid_"}}"#;
    assert_eq!(
        found(&[CREATE, ADD_A, unknown, SAVE]),
        json!([
            "op_invalid",
            "unknown_value",
            "style",
            3,
            "/fill/pattern",
            "solid"
        ])
    );
}
