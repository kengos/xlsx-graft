//! The `note` op that is not valid, end to end: the whole `op_invalid` of each
//! fault, and no workbook.

use super::auto_filter::{OPEN, SAVE, found};
use super::hyperlink_book::linked;
use super::note_book::note_on;
use serde_json::{Value, json};

#[test]
fn each_fault_of_the_op_is_reported_at_its_place_and_no_workbook_is_written() {
    let input = linked("", "");
    let long = format!(r#""text":"{}""#, "a".repeat(32_768));
    let name = format!(r#""text":"a","author":"{}""#, "a".repeat(256));
    for (at, keys, reason, pointer, hint) in [
        ("B2", r#""author":"Kim""#, "required", "", "text"),
        ("B2", r#""text":1"#, "wrong_type", "/text", "a string"),
        (
            "B2",
            r#""text":"a","author":null"#,
            "wrong_type",
            "/author",
            "a string",
        ),
        (
            "B2",
            r#""text":"a","visible":true"#,
            "unknown_key",
            "/visible",
            "",
        ),
        ("B2:C3", r#""text":"a""#, "not_cell_reference", "/at", ""),
        (
            "B2",
            r#""text":"""#,
            "out_of_range",
            "/text",
            "1 to 32767 UTF-16 code units",
        ),
        (
            "B2",
            &long,
            "out_of_range",
            "/text",
            "1 to 32767 UTF-16 code units",
        ),
        (
            "B2",
            r#""text":"a\u0001""#,
            "out_of_range",
            "/text",
            "no characters that XML cannot hold",
        ),
        (
            "B2",
            &name,
            "out_of_range",
            "/author",
            "0 to 255 UTF-16 code units",
        ),
        (
            "B2",
            r#""text":"a","author":"a\nb""#,
            "out_of_range",
            "/author",
            "no control characters",
        ),
        (
            "B2",
            r#""text":"a","author":"tc={0}""#,
            "out_of_range",
            "/author",
            "not starting with tc=",
        ),
    ] {
        // `found` asserts that there is no workbook.
        assert_eq!(
            found(&[OPEN, &note_on("Data", at, keys), SAVE], Some(&input)),
            json!({
                "code": "op_invalid",
                "args": {"reason": reason, "op": "note", "hint": hint},
                "location": {"line": 2, "pointer": pointer},
            }),
            "{keys:.60}"
        );
    }
}

/// The `op_invalid` of a session whose second line is `op`.
fn invalid(op: &str) -> Value {
    found(&[OPEN, op, SAVE], Some(&linked("", "")))
}

fn fault(reason: &str, pointer: &str, hint: &str) -> Value {
    json!({
        "code": "op_invalid",
        "args": {"reason": reason, "op": "note", "hint": hint},
        "location": {"line": 2, "pointer": pointer},
    })
}

#[test]
fn the_sheet_and_the_cell_are_strings_that_the_op_has() {
    for (keys, reason, pointer, hint) in [
        (r#""at":"B2","text":"a""#, "required", "", "sheet"),
        (r#""sheet":"Data","text":"a""#, "required", "", "at"),
        (
            r#""sheet":1,"at":"B2","text":"a""#,
            "wrong_type",
            "/sheet",
            "a string",
        ),
        (
            r#""sheet":"Data","at":2,"text":"a""#,
            "wrong_type",
            "/at",
            "a string",
        ),
    ] {
        let op = format!(r#"{{"op":"note",{keys}}}"#);
        assert_eq!(invalid(&op), fault(reason, pointer, hint), "{keys}");
    }
}

#[test]
fn the_faults_of_one_op_are_reported_in_the_order_of_its_keys() {
    let long = "\\u0001".repeat(32_768);
    let name = "a\\n".repeat(128);
    // Each op has the faults of those after it: a sheet that is not there last.
    for (keys, expected) in [
        (
            format!(r#""visible":true,"at":"B","text":"{long}","author":"{name}""#),
            fault("unknown_key", "/visible", ""),
        ),
        (
            format!(r#""sheet":"Gone","at":"B","text":"{long}","author":"{name}""#),
            fault("not_cell_reference", "/at", ""),
        ),
        (
            format!(r#""sheet":"Gone","at":"B2","text":"{long}","author":"{name}""#),
            fault("out_of_range", "/text", "1 to 32767 UTF-16 code units"),
        ),
        (
            format!(r#""sheet":"Gone","at":"B2","text":"\u0001","author":"{name}""#),
            fault(
                "out_of_range",
                "/text",
                "no characters that XML cannot hold",
            ),
        ),
        (
            format!(r#""sheet":"Gone","at":"B2","text":"a","author":"{name}""#),
            fault("out_of_range", "/author", "0 to 255 UTF-16 code units"),
        ),
        (
            r#""sheet":"Gone","at":"B2","text":"a","author":"tc=\n""#.to_owned(),
            fault("out_of_range", "/author", "no control characters"),
        ),
        (
            r#""sheet":"Gone","at":"B2","text":"a","author":"tc=""#.to_owned(),
            fault("out_of_range", "/author", "not starting with tc="),
        ),
    ] {
        assert_eq!(
            invalid(&format!(r#"{{"op":"note",{keys}}}"#)),
            expected,
            "{keys:.60}"
        );
    }
}
