//! The `hyperlink` op read from its JSON: what it holds, each fault with its
//! place and hint, and which fault of several is reported.

use super::{Destination, HyperlinkOp};
use crate::write::content_op::ContentOp;
use crate::write::content_op::tests::{content, fault, is};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason::{
    DestinationsTooMany, NotRange, OutOfRange, Required, UnknownKey, UrlInvalid, WrongType,
};
use xlsx_graft_write::sheet::CellRange;

const URL_LENGTH: &str = "1 to 2079 UTF-16 code units";
const SCHEME: &str = "http://, https:// or mailto: and something after it";
const WHITE: &str = "no white space or control characters";
const ENCODED: &str = r#"< > " \ ^ { } and the backtick percent-encoded"#;
const ONE: &str = "at most one #";

/// The JSON of an op on `B3` of `S` with the keys of `more`.
fn op(more: &Value) -> String {
    let mut op = json!({"op": "hyperlink", "sheet": "S", "range": "B3"});
    for (key, value) in more.as_object().unwrap() {
        op[key] = value.clone();
    }
    op.to_string()
}

fn link(more: &Value) -> HyperlinkOp {
    let ContentOp::Hyperlink(link) = content(&op(more)).op else {
        panic!("not hyperlink");
    };
    link
}

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

#[test]
fn each_destination_is_read() {
    assert_eq!(content(&op(&json!({"url": "http://a"}))).sheet, "S");
    let expected = HyperlinkOp {
        range: range("B3"),
        to: Destination::Url("http://a".to_owned()),
        tooltip: Some("Open".to_owned()),
    };
    let given = json!({"url": "http://a", "tooltip": "Open"});
    assert_eq!(link(&given), expected);
    let cells = |range_text| Destination::Cells {
        sheet: "T".to_owned(),
        range: range(range_text),
    };
    let given = json!({"target": {"sheet": "T"}, "range": "D2:C4"});
    let expected = HyperlinkOp {
        range: range("C2:D4"),
        to: cells("A1"),
        tooltip: None,
    };
    assert_eq!(link(&given), expected);
    let given = json!({"target": {"sheet": "T", "range": "B2:C3"}});
    assert_eq!(link(&given).to, cells("B2:C3"));
    let given = json!({"definedName": "Total"});
    assert_eq!(link(&given).to, Destination::Name("Total".to_owned()));
}

#[test]
fn a_url_is_taken_as_it_is_written() {
    for url in [
        "https://example.com/?a=1&b=2",
        "HTTP://EXAMPLE.COM",
        "MailTo:a@example.com?subject=b",
        "https://example.com/guide#top",
        "https://example.com/guide#",
        "https://example.com/[a]|'(b)%20日本語",
    ] {
        let to = link(&json!({ "url": url })).to;
        assert_eq!(to, Destination::Url(url.to_owned()));
    }
    // 2,079 code units, two for each character past U+FFFF.
    let longest = format!("http://a{}{}", "𠮷".repeat(1_000), "b".repeat(71));
    let to = link(&json!({ "url": longest })).to;
    assert_eq!(to, Destination::Url(longest));
}

#[test]
fn a_url_that_breaks_a_rule_is_refused_by_the_first_it_breaks() {
    let invalid = |url: &str, hint: &str| {
        assert_eq!(
            fault(&op(&json!({ "url": url }))),
            is(UrlInvalid, "/url", hint)
        );
    };
    for url in [
        "example.com",
        "ftp://example.com/",
        "file:///a",
        "#A1",
        "http:/a",
        "http://",
        "https://#top",
        "mailto:",
        "ht",
        "日本語",
        "javascript:alert(1) #a#b",
    ] {
        invalid(url, SCHEME);
    }
    for white in [
        " ", "\t", "\n", "\u{1}", "\u{7f}", "\u{3000}", "\u{feff}", "\u{ffff}",
    ] {
        invalid(&format!("http://a/{white}"), WHITE);
    }
    invalid("http://a/#b# <", WHITE);
    for c in ["<", ">", "\"", "\\", "^", "{", "}", "`"] {
        invalid(&format!("http://a/{c}##"), ENCODED);
    }
    invalid("http://a/#b#c", ONE);
    for url in [String::new(), format!("ftp://a {}", "b".repeat(2_072))] {
        assert_eq!(
            fault(&op(&json!({ "url": url }))),
            is(OutOfRange, "/url", URL_LENGTH)
        );
    }
}

#[test]
fn a_tooltip_has_1_to_255_code_units_and_no_control_character() {
    let tooltip = |text: &str| json!({"url": "http://a", "tooltip": text});
    let longest = format!("{}b", "𠮷".repeat(127));
    assert_eq!(link(&tooltip(&longest)).tooltip, Some(longest.clone()));
    for text in [String::new(), longest + "\n"] {
        assert_eq!(
            fault(&op(&tooltip(&text))),
            is(OutOfRange, "/tooltip", "1 to 255 UTF-16 code units")
        );
    }
    for text in ["a\nb", "\u{85}", "\u{fffe}"] {
        assert_eq!(
            fault(&op(&tooltip(text))),
            is(OutOfRange, "/tooltip", "no control characters")
        );
    }
}

#[test]
fn an_op_gives_one_destination() {
    assert_eq!(fault(&op(&json!({}))), is(Required, "", "url"));
    for given in [
        json!({"url": "", "target": 1}),
        json!({"target": {}, "definedName": null}),
        json!({"url": "a", "target": {}, "definedName": "b"}),
    ] {
        assert_eq!(
            fault(&op(&given)),
            is(DestinationsTooMany, "", "url, target or definedName")
        );
    }
}

#[test]
fn each_fault_says_where_it_is_and_the_first_read_is_reported() {
    // One more fault in each line: the one read before it goes first.
    let faults = [
        (json!({"tooltip": 1}), WrongType, "/tooltip", "a string"),
        (json!({"url": 1}), WrongType, "/url", "a string"),
        (json!({"range": "B"}), NotRange, "/range", ""),
        (json!({"range": 1}), WrongType, "/range", "a string"),
        (json!({"sheet": 1}), WrongType, "/sheet", "a string"),
        (json!({"uri": 1}), UnknownKey, "/uri", ""),
    ];
    let mut given = json!({"url": "http://a"});
    for (more, reason, pointer, hint) in faults {
        for (key, value) in more.as_object().unwrap() {
            given[key] = value.clone();
        }
        assert_eq!(fault(&op(&given)), is(reason, pointer, hint));
    }
    let named = json!({"definedName": 1});
    let expected = is(WrongType, "/definedName", "a string");
    assert_eq!(fault(&op(&named)), expected);
    let left_out = r#"{"op":"hyperlink","sheet":"S","url":"http://a"}"#;
    assert_eq!(fault(left_out), is(Required, "", "range"));
}

#[test]
fn a_target_is_an_object_of_a_sheet_and_a_range() {
    for (target, reason, pointer, hint) in [
        (json!("T!A1"), WrongType, "/target", "an object"),
        (json!({"range": "x"}), Required, "/target", "sheet"),
        (
            json!({"sheet": "T", "range": "x"}),
            NotRange,
            "/target/range",
            "",
        ),
        (
            json!({"sheet": 1, "range": "x"}),
            WrongType,
            "/target/sheet",
            "a string",
        ),
        (
            json!({"sheet": "T", "range": 1}),
            WrongType,
            "/target/range",
            "a string",
        ),
        (
            json!({"sheet": 1, "cell": "A1"}),
            UnknownKey,
            "/target/cell",
            "",
        ),
    ] {
        assert_eq!(
            fault(&op(&json!({"target": target, "tooltip": 1}))),
            is(reason, pointer, hint)
        );
    }
}
