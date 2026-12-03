//! The ops read from their JSON: what each takes, and the fault, with its
//! reason, pointer and hint, of each way a line is not an op.

use super::{Properties, create, name, open, save, unknown};
use crate::write::fields::OpFault;
use crate::write::stop::Stop;
use serde_json::json;
use xlsx_graft_cell::DateTime;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::blank::Defaults;

/// Every op the engine takes.
const OPS: [&str; 3] = ["create", "open", "save"];

/// The line `bytes` read as the first line of a session: the op, or the fault
/// of the op.
fn read(bytes: &[u8]) -> Result<super::Raw, OpFault> {
    match super::read(1, bytes.to_vec()) {
        Ok(raw) => Ok(raw),
        Err(Stop::Invalid { line, fault, .. }) => {
            assert_eq!(line, 1);
            Err(fault)
        }
        Err(other) => panic!("not a fault of an op: {other:?}"),
    }
}

fn raw(text: &str) -> super::Raw {
    read(text.as_bytes()).unwrap()
}

fn fault(reason: OpReason, pointer: &str, hint: &str) -> OpFault {
    OpFault::at(reason, pointer, hint)
}

fn date(text: &str) -> Option<DateTime> {
    Some(DateTime::from_iso(text).unwrap())
}

#[test]
fn a_line_is_read_as_the_name_of_its_op() {
    assert_eq!(raw(r#"{"op":"create","x":1}"#).name, "create");
    assert_eq!(raw(r#"{"op":"addSheet"}"#).name, "addSheet");
}

#[test]
fn a_line_is_malformed_not_object_or_a_fault_of_the_op_key() {
    let fault_of = |text: &str| read(text.as_bytes()).err().unwrap();
    assert_eq!(
        fault_of("not json"),
        OpFault::bare(OpReason::Malformed, "column 2")
    );
    assert_eq!(
        fault_of(r#"{"op":"#),
        OpFault::bare(OpReason::Malformed, "column 6")
    );
    assert_eq!(
        read(&[0xff, 0xfe]).err().unwrap().reason,
        OpReason::Malformed
    );
    assert_eq!(fault_of("[]"), fault(OpReason::NotObject, "", ""));
    assert_eq!(fault_of("3"), fault(OpReason::NotObject, "", ""));
    assert_eq!(fault_of("{}"), fault(OpReason::Required, "", "op"));
    assert_eq!(
        fault_of(r#"{"op":3}"#),
        fault(OpReason::WrongType, "/op", "a string")
    );
}

#[test]
fn the_op_name_a_line_writes_is_its_op_string_or_empty() {
    assert_eq!(name(br#"{"op":"addSheet","x":1}"#), "addSheet");
    for text in ["", "not json", "[]", "{}", r#"{"op":3}"#, r#"["op"]"#] {
        assert_eq!(name(text.as_bytes()), "", "{text:?}");
    }
}

#[test]
fn an_op_the_engine_does_not_take_is_unknown_at_its_name() {
    assert_eq!(
        unknown(&raw(r#"{"op":"addSheet"}"#), &OPS),
        fault(OpReason::UnknownValue, "/op", "")
    );
    assert_eq!(
        unknown(&raw(r#"{"op":"Save"}"#), &OPS),
        fault(OpReason::UnknownValue, "/op", "")
    );
}

#[test]
fn an_unknown_op_hints_only_the_known_op_that_its_camel_case_spelling_is() {
    for (written, hint) in [("create_", "create"), ("open_", "open"), ("save_", "save")] {
        let line = format!(r#"{{"op":"{written}"}}"#);
        assert_eq!(
            unknown(&raw(&line), &OPS),
            fault(OpReason::UnknownValue, "/op", hint)
        );
    }
    assert_eq!(
        unknown(&raw(r#"{"op":"add_sheet"}"#), &OPS),
        fault(OpReason::UnknownValue, "/op", "")
    );
}

#[test]
fn an_unknown_op_hints_only_an_op_that_is_valid_where_it_is_written() {
    let hint =
        |written: &str, valid: &[&str]| unknown(&raw(&format!(r#"{{"op":"{written}"}}"#)), valid);
    assert_eq!(
        hint("create_", &["save"]),
        fault(OpReason::UnknownValue, "/op", "")
    );
    assert_eq!(
        hint("save_", &["save"]),
        fault(OpReason::UnknownValue, "/op", "save")
    );
}

#[test]
fn create_with_nothing_else_takes_the_default_blank_workbook() {
    let (defaults, rules) = create(&raw(r#"{"op":"create"}"#)).unwrap();
    assert_eq!(defaults, Defaults::default());
    assert_eq!(rules, None);
}

#[test]
fn create_takes_a_font_a_row_height_and_rules() {
    let text = r#"{"op":"create","default":{"font":{"name":"Yu Gothic","size":11},"rowHeight":20},"rules":{"failOn":"warn"}}"#;
    let (defaults, rules) = create(&raw(text)).unwrap();
    let font = xlsx_graft_write::blank::DefaultFont::new("Yu Gothic", 11.0).unwrap();
    assert_eq!(defaults, Defaults::new(Some(font), Some(20.0)).unwrap());
    assert_eq!(rules, Some(json!({"failOn": "warn"})));
    let (alone, _) = create(&raw(r#"{"op":"create","default":{"rowHeight":20}}"#)).unwrap();
    assert_eq!(alone, Defaults::new(None, Some(20.0)).unwrap());
}

#[test]
fn the_faults_of_create_say_where_in_the_op_they_are() {
    let fault_of = |text: &str| create(&raw(text)).err().unwrap();
    let cases = [
        (
            r#"{"op":"create","foo":1}"#,
            fault(OpReason::UnknownKey, "/foo", ""),
        ),
        (
            r#"{"op":"create","default":3}"#,
            fault(OpReason::WrongType, "/default", "an object"),
        ),
        (
            r#"{"op":"create","default":{"row_height":3}}"#,
            fault(OpReason::UnknownKey, "/default/row_height", "rowHeight"),
        ),
        (
            r#"{"op":"create","default":{"font":{}}}"#,
            fault(OpReason::Required, "/default/font", "name"),
        ),
        (
            r#"{"op":"create","default":{"font":{"name":"A"}}}"#,
            fault(OpReason::Required, "/default/font", "size"),
        ),
        (
            r#"{"op":"create","default":{"font":{"name":1,"size":11}}}"#,
            fault(OpReason::WrongType, "/default/font/name", "a string"),
        ),
        (
            r#"{"op":"create","default":{"font":{"name":"A","size":"11"}}}"#,
            fault(OpReason::WrongType, "/default/font/size", "a number"),
        ),
        (
            r#"{"op":"create","default":{"font":{"name":"","size":11}}}"#,
            fault(
                OpReason::OutOfRange,
                "/default/font/name",
                "a name of one or more characters XML 1.0 can hold",
            ),
        ),
        (
            r#"{"op":"create","default":{"font":{"name":"A","size":0}}}"#,
            fault(OpReason::OutOfRange, "/default/font/size", "1 to 409"),
        ),
        (
            r#"{"op":"create","default":{"font":{"name":"A","size":410}}}"#,
            fault(OpReason::OutOfRange, "/default/font/size", "1 to 409"),
        ),
        (
            r#"{"op":"create","default":{"rowHeight":"20"}}"#,
            fault(OpReason::WrongType, "/default/rowHeight", "a number"),
        ),
        (
            r#"{"op":"create","default":{"rowHeight":410}}"#,
            fault(OpReason::OutOfRange, "/default/rowHeight", "0 to 409"),
        ),
        (
            r#"{"op":"create","default":{"rowHeight":-1}}"#,
            fault(OpReason::OutOfRange, "/default/rowHeight", "0 to 409"),
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(fault_of(text), expected, "{text}");
    }
}

#[test]
fn a_key_the_op_does_not_take_is_reported_before_a_fault_of_a_value() {
    let text = r#"{"op":"create","default":{"rowHeight":"x","zzz":1}}"#;
    assert_eq!(
        create(&raw(text)).err().unwrap(),
        fault(OpReason::UnknownKey, "/default/zzz", "")
    );
}

#[test]
fn open_takes_rules_and_nothing_else() {
    assert_eq!(open(&raw(r#"{"op":"open"}"#)), Ok(None));
    assert_eq!(
        open(&raw(r#"{"op":"open","rules":{"failOn":"warn"}}"#)),
        Ok(Some(json!({"failOn": "warn"})))
    );
    assert_eq!(
        open(&raw(r#"{"op":"open","default":{}}"#)),
        Err(fault(OpReason::UnknownKey, "/default", ""))
    );
}

#[test]
fn save_takes_the_dates_a_workbook_gets() {
    assert_eq!(
        save(&raw(r#"{"op":"save"}"#), false),
        Ok(Properties::default())
    );
    let both = r#"{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:34:56Z"}}"#;
    assert_eq!(
        save(&raw(both), false),
        Ok(Properties {
            created: date("2026-01-01T00:00:00"),
            modified: date("2026-11-30T12:34:56"),
        })
    );
    let modified = r#"{"op":"save","properties":{"modified":"2026-11-30T12:34:56Z"}}"#;
    assert_eq!(
        save(&raw(modified), true),
        Ok(Properties {
            created: None,
            modified: date("2026-11-30T12:34:56"),
        })
    );
}

#[test]
fn the_faults_of_save_say_where_in_the_op_they_are() {
    let fault_of = |text: &str, opened| save(&raw(text), opened).err().unwrap();
    let form = |pointer| fault(OpReason::NotDate, pointer, "YYYY-MM-DDThh:mm:ssZ");
    assert_eq!(
        fault_of(r#"{"op":"save","x":1}"#, false),
        fault(OpReason::UnknownKey, "/x", "")
    );
    assert_eq!(
        fault_of(r#"{"op":"save","properties":1}"#, false),
        fault(OpReason::WrongType, "/properties", "an object")
    );
    assert_eq!(
        fault_of(r#"{"op":"save","properties":{"modifed":1}}"#, false),
        fault(OpReason::UnknownKey, "/properties/modifed", "")
    );
    assert_eq!(
        fault_of(r#"{"op":"save","properties":{"modified":5}}"#, false),
        fault(OpReason::WrongType, "/properties/modified", "a string")
    );
    assert_eq!(
        fault_of(
            r#"{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":null}}"#,
            false
        ),
        fault(OpReason::WrongType, "/properties/modified", "a string")
    );
    for bad in [
        "",
        "Z",
        "2026-11-30T12:34:56",
        "2026-11-30T12:34:56z",
        "2026-11-30T12:34:56+00:00",
        "2026-11-30T12:34:56.5Z",
        "2026-11-30T12:34Z",
        "2026-11-30T12:34.56Z",
        "2026-11-30 12:34:56Z",
        "2026-02-30T12:34:56Z",
        "2026-11-30T24:00:00Z",
        "0000-01-01T00:00:00Z",
        "２０２６-11-30T12:34:56Z",
    ] {
        let text = json!({"op": "save", "properties": {"created": bad}}).to_string();
        assert_eq!(fault_of(&text, false), form("/properties/created"), "{bad}");
    }
}

#[test]
fn an_opened_workbook_keeps_its_created_date_whatever_the_date_is() {
    for created in [json!("2026-01-01T00:00:00Z"), json!("nonsense"), json!(7)] {
        let text = json!({"op": "save", "properties": {"created": created}}).to_string();
        assert_eq!(
            save(&raw(&text), true),
            Err(fault(OpReason::CreatedOnOpen, "/properties/created", ""))
        );
    }
}
