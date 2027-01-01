//! The `note` op read from its JSON: what it holds, each fault with its place
//! and hint, and which fault of several is reported.

use super::NoteOp;
use crate::write::content_op::ContentOp;
use crate::write::content_op::tests::{content, fault, is};
use serde_json::{Value, json};
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason::{
    NotCellReference, OutOfRange, Required, UnknownKey, WrongType,
};

/// The JSON of an op on `B2` of `S` with the keys of `more`.
fn op(more: &Value) -> String {
    let mut op = json!({"op": "note", "sheet": "S", "at": "B2"});
    for (key, value) in more.as_object().unwrap() {
        op[key] = value.clone();
    }
    op.to_string()
}

fn note(more: &Value) -> NoteOp {
    let ContentOp::Note(note) = content(&op(more)).op else {
        panic!("not note");
    };
    note
}

#[test]
fn a_note_holds_its_cell_its_text_and_its_author() {
    let expected = |text: &str, author: &str| NoteOp {
        at: CellRef::parse("B2").unwrap(),
        text: text.to_owned(),
        author: author.to_owned(),
    };
    assert_eq!(
        note(&json!({"text": "a\nb", "author": "Kim"})),
        expected("a\nb", "Kim")
    );
    assert_eq!(note(&json!({"text": "a"})), expected("a", ""));
    assert_eq!(note(&json!({"text": " ", "author": ""})), expected(" ", ""));
}

#[test]
fn each_line_break_of_a_text_is_a_line_feed() {
    let given = note(&json!({"text": "a\r\nb\rc\r\r\nd\n\re\tf"}));
    assert_eq!(given.text, "a\nb\nc\n\nd\n\ne\tf");
}

#[test]
fn a_text_has_1_to_32767_code_units_that_xml_can_hold() {
    let longest = format!("{}b", "𠮷".repeat(16_383));
    assert_eq!(note(&json!({ "text": longest })).text, longest);
    for text in [String::new(), longest + "\u{1}"] {
        assert_eq!(
            fault(&op(&json!({ "text": text }))),
            is(OutOfRange, "/text", "1 to 32767 UTF-16 code units")
        );
    }
    for text in ["a\u{1}", "\u{0}", "\u{fffe}"] {
        assert_eq!(
            fault(&op(&json!({ "text": text }))),
            is(OutOfRange, "/text", "no characters that XML cannot hold")
        );
    }
}

#[test]
fn an_author_has_0_to_255_code_units_and_no_control_character() {
    let by = |author: &str| json!({"text": "a", "author": author});
    let longest = format!("{}b", "𠮷".repeat(127));
    assert_eq!(note(&by(&longest)).author, longest);
    assert_eq!(
        fault(&op(&by(&(longest + "\n")))),
        is(OutOfRange, "/author", "0 to 255 UTF-16 code units")
    );
    for author in ["a\nb", "tc=\u{85}", "\u{fffe}"] {
        assert_eq!(
            fault(&op(&by(author))),
            is(OutOfRange, "/author", "no control characters")
        );
    }
}

#[test]
fn an_author_does_not_start_as_that_of_a_threaded_comment() {
    let by = |author: &str| json!({"text": "a", "author": author});
    assert_eq!(
        fault(&op(&by("tc={0}"))),
        is(OutOfRange, "/author", "not starting with tc=")
    );
    for author in ["TC=", " tc=", "tc"] {
        assert_eq!(note(&by(author)).author, author);
    }
}

#[test]
fn each_fault_says_where_it_is_and_the_first_read_is_reported() {
    // One more fault in each line: the one read before it goes first.
    let faults = [
        (json!({"author": 1}), WrongType, "/author", "a string"),
        (json!({"text": 1}), WrongType, "/text", "a string"),
        (json!({"at": "B2:B3"}), NotCellReference, "/at", ""),
        (json!({"at": 1}), WrongType, "/at", "a string"),
        (json!({"sheet": 1}), WrongType, "/sheet", "a string"),
        (json!({"range": 1}), UnknownKey, "/range", ""),
    ];
    let mut given = json!({"text": "a"});
    for (more, reason, pointer, hint) in faults {
        for (key, value) in more.as_object().unwrap() {
            given[key] = value.clone();
        }
        assert_eq!(fault(&op(&given)), is(reason, pointer, hint));
    }
    let left_out = r#"{"op":"note","sheet":"S","text":"a"}"#;
    assert_eq!(fault(left_out), is(Required, "", "at"));
    assert_eq!(fault(&op(&json!({}))), is(Required, "", "text"));
}
