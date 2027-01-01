//! The `note` op that is not valid, end to end: the whole `op_invalid` of each
//! fault, and no workbook.

use super::auto_filter::{OPEN, SAVE, found};
use super::hyperlink_book::linked;
use super::note_book::note_on;
use serde_json::json;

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
