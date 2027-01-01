//! The `hyperlink` op that is not valid, end to end: the whole `op_invalid` of
//! each fault, and no workbook.

use super::auto_filter::{OPEN, SAVE, found};
use super::hyperlink_book::linked;
use serde_json::json;

#[test]
fn each_fault_of_the_op_is_reported_at_its_place_and_no_workbook_is_written() {
    let scheme = "http://, https:// or mailto: and something after it";
    let white = "no white space or control characters";
    let encoded = r#"< > " \ ^ { } and the backtick percent-encoded"#;
    let one = "url, target or definedName";
    let long = format!(r#""range":"A1","url":"http://a/{}""#, "b".repeat(2_071));
    let tip = format!(
        r#""range":"A1","url":"http://a","tooltip":"{}""#,
        "b".repeat(256)
    );
    let input = linked("", "");
    for (keys, reason, pointer, hint) in [
        (
            r#""range":"A1","url":"ftp://a""#,
            "url_invalid",
            "/url",
            scheme,
        ),
        (
            r#""range":"A1","url":"http://a b""#,
            "url_invalid",
            "/url",
            white,
        ),
        (
            r#""range":"A1","url":"http://a/<b>""#,
            "url_invalid",
            "/url",
            encoded,
        ),
        (
            r#""range":"A1","url":"http://a/#b#c""#,
            "url_invalid",
            "/url",
            "at most one #",
        ),
        (
            r#""range":"A1","url":"http://a","definedName":"Total""#,
            "destinations_too_many",
            "",
            one,
        ),
        (r#""url":"http://a""#, "required", "", "range"),
        (r#""range":"A1""#, "required", "", "url"),
        (
            r#""range":"A1","target":{}"#,
            "required",
            "/target",
            "sheet",
        ),
        (r#""range":"A1","url":1"#, "wrong_type", "/url", "a string"),
        (
            r#""range":"A1","target":"Data""#,
            "wrong_type",
            "/target",
            "an object",
        ),
        (
            r#""range":"A1","uri":"http://a""#,
            "unknown_key",
            "/uri",
            "",
        ),
        (
            r#""range":"A1","target":{"sheet":"Data","cell":"A1"}"#,
            "unknown_key",
            "/target/cell",
            "",
        ),
        (r#""range":"A","url":"http://a""#, "not_range", "/range", ""),
        (
            r#""range":"A1","target":{"sheet":"Data","range":"1"}"#,
            "not_range",
            "/target/range",
            "",
        ),
        (&long, "out_of_range", "/url", "1 to 2079 UTF-16 code units"),
        (
            &tip,
            "out_of_range",
            "/tooltip",
            "1 to 255 UTF-16 code units",
        ),
        (
            r#""range":"A1","url":"http://a","tooltip":"a\nb""#,
            "out_of_range",
            "/tooltip",
            "no control characters",
        ),
    ] {
        let op = format!(r#"{{"op":"hyperlink","sheet":"Data",{keys}}}"#);
        // `found` asserts that there is no workbook.
        assert_eq!(
            found(&[OPEN, &op, SAVE], Some(&input)),
            json!({
                "code": "op_invalid",
                "args": {"reason": reason, "op": "hyperlink", "hint": hint},
                "location": {"line": 2, "pointer": pointer},
            }),
            "{op}"
        );
    }
}
