//! The session through its public entry: the order of the ops, each fault
//! that ends it and where it is reported, the rules of an op, and the
//! failures of the engine.

use crate::report::Report;
use crate::support::{
    FIXTURES, LongGone, assert_said_at_length, package, played, played_under, rels,
    with_an_error_found_on_open,
};
use crate::write::session::{Opener, Reader, Sink, run};
use crate::write::stop::Stop;
use crate::{FailOn, Failure, Input, Policy, WriteLimits, WriteRequest};
use serde_json::Value;
use std::io::{self, BufRead, Cursor, Read, Seek, SeekFrom};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_verify::Baseline;

const ADD: &str = r#"{"op":"addSheet","name":"Sheet1"}"#;
const MODIFIED: &str = r#"{"op":"save","properties":{"modified":"2026-11-30T12:00:00Z"}}"#;

fn table() -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/table.xlsx")).unwrap()
}

/// What a diagnostic says about an op: its code, reason, `args.op`, line and
/// pointer (each `null` when it has none) and hint.
type Found = (String, Value, Value, Value, Value, Value);

/// The first diagnostic of `report`.
fn first(report: &Value) -> Found {
    let found = &report["diagnostics"][0];
    (
        found["code"].as_str().unwrap().to_owned(),
        found["args"]["reason"].clone(),
        found["args"]["op"].clone(),
        found["location"]["line"].clone(),
        found["location"]["pointer"].clone(),
        found["args"]["hint"].clone(),
    )
}

/// The `op_invalid` of `reason` for the op written `op` on line `line`.
fn invalid(reason: &str, op: &str, line: u64, pointer: Option<&str>, hint: &str) -> Found {
    (
        "op_invalid".to_owned(),
        Value::from(reason),
        Value::from(op),
        Value::from(line),
        pointer.map_or(Value::Null, Value::from),
        Value::from(hint),
    )
}

#[test]
fn each_way_the_ops_are_not_in_order_ends_the_session_at_the_first_fault() {
    let create = r#"{"op":"create"}"#;
    let cases = [
        ("", None, invalid("missing_open", "", 1, None, "")),
        ("\n  \n", None, invalid("missing_open", "", 3, None, "")),
        (
            MODIFIED,
            None,
            invalid("missing_open", "save", 1, Some("/op"), ""),
        ),
        (
            r#"{"op":"addSheet"}"#,
            None,
            invalid("missing_open", "addSheet", 1, Some("/op"), ""),
        ),
        (
            r#"{"op":"open_"}"#,
            None,
            invalid("missing_open", "open_", 1, Some("/op"), "open"),
        ),
        (
            r#"{"op":"create_"}"#,
            None,
            invalid("missing_open", "create_", 1, Some("/op"), "create"),
        ),
        (
            r#"{"op":"save_"}"#,
            None,
            invalid("missing_open", "save_", 1, Some("/op"), ""),
        ),
        (
            &format!("{create}\n"),
            None,
            invalid("missing_save", "", 2, None, ""),
        ),
        (
            &format!("{create}\n\n \n"),
            None,
            invalid("missing_save", "", 4, None, ""),
        ),
        (
            &format!("{create}\n{create}"),
            None,
            invalid("open_not_first", "create", 2, Some("/op"), ""),
        ),
        (
            &format!("{create}\n{{\"op\":\"open\"}}"),
            None,
            invalid("open_not_first", "open", 2, Some("/op"), ""),
        ),
        (
            &format!("{create}\n{{\"op\":\"add_sheet\"}}"),
            None,
            invalid("unknown_value", "add_sheet", 2, Some("/op"), "addSheet"),
        ),
        (
            &format!("{create}\n{{\"op\":\"addSheet\"}}"),
            None,
            invalid("required", "addSheet", 2, Some(""), "name"),
        ),
        (
            &format!("{create}\n{MODIFIED}"),
            None,
            invalid("no_sheet_added", "save", 2, None, "addSheet"),
        ),
        (
            &format!("{create}\n{ADD}\n{MODIFIED}\n{MODIFIED}"),
            None,
            invalid("line_after_save", "save", 4, None, ""),
        ),
        (
            &format!("{create}\n{ADD}\n{MODIFIED}\n\n  \nnot json"),
            None,
            invalid("line_after_save", "", 6, None, ""),
        ),
        (
            &format!("{create}\n{ADD}\n{MODIFIED}\n{{\"op\":\"addSheet\"}}"),
            None,
            invalid("line_after_save", "addSheet", 4, None, ""),
        ),
        (
            &format!("{create}\n{{\"op\":\"save_\"}}"),
            None,
            invalid("unknown_value", "save_", 2, Some("/op"), "save"),
        ),
        (
            &format!("{create}\n{{\"op\":\"create_\"}}"),
            None,
            invalid("unknown_value", "create_", 2, Some("/op"), ""),
        ),
        (
            &format!("{create}\n{{\"op\":\"open_\"}}"),
            None,
            invalid("unknown_value", "open_", 2, Some("/op"), ""),
        ),
        (
            create,
            Some(&b"x"[..]),
            invalid("input_given", "create", 1, Some("/op"), ""),
        ),
        (
            r#"{"op":"open"}"#,
            None,
            invalid("input_missing", "open", 1, Some("/op"), ""),
        ),
    ];
    for (ops, input, expected) in cases {
        let (report, bytes) = played(ops, input);
        assert_eq!(report["ok"], false, "{ops:?}");
        assert_eq!(bytes, None, "{ops:?}");
        assert_eq!(report["counts"]["error"], 1, "{ops:?}");
        assert_eq!(first(&report), expected, "{ops:?}");
    }
}

#[test]
fn a_fault_of_an_op_is_reported_with_its_line_and_its_place_in_the_op() {
    let create = |op: &str| format!("{op}\n");
    let cases = [
        (
            create("not json"),
            invalid("malformed", "", 1, None, "column 2"),
        ),
        (create("[]"), invalid("not_object", "", 1, Some(""), "")),
        (
            String::from("{\"op\":\"create\"}\nnot json"),
            invalid("malformed", "", 2, None, "column 2"),
        ),
        (
            String::from("{\"op\":\"create\"}\n{\"op\":3}"),
            invalid("wrong_type", "", 2, Some("/op"), "a string"),
        ),
        (create("{}"), invalid("required", "", 1, Some(""), "op")),
        (
            create(r#"{"op":1}"#),
            invalid("wrong_type", "", 1, Some("/op"), "a string"),
        ),
        (
            create(r#"{"op":"create","foo":1}"#),
            invalid("unknown_key", "create", 1, Some("/foo"), ""),
        ),
        (
            "\n\n{\"op\":\"create\",\"default\":{\"font\":{\"name\":\"A\",\"size\":0}}}".to_owned(),
            invalid(
                "out_of_range",
                "create",
                3,
                Some("/default/font/size"),
                "1 to 409",
            ),
        ),
        (
            String::from("{\"op\":\"create\"}\n{\"op\":\"save\",\"foo\":1}"),
            invalid("unknown_key", "save", 2, Some("/foo"), ""),
        ),
        (
            String::from(
                r#"{"op":"create"}
{"op":"save","properties":{"modified":"x"}}"#,
            ),
            invalid(
                "not_date",
                "save",
                2,
                Some("/properties/modified"),
                "YYYY-MM-DDThh:mm:ssZ",
            ),
        ),
    ];
    for (ops, expected) in cases {
        let (report, bytes) = played(&ops, None);
        assert_eq!(
            (report["ok"].clone(), bytes),
            (Value::Bool(false), None),
            "{ops:?}"
        );
        assert_eq!(first(&report), expected, "{ops:?}");
    }
}

#[test]
fn a_line_longer_than_the_limit_ends_the_session_at_that_line() {
    let limits = WriteLimits {
        max_line_bytes: 20,
        ..WriteLimits::default()
    };
    let ops = "{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"A\"}\n{\"op\":\"save\",\"properties\":{}}\n";
    let (report, bytes) = played_under(ops, None, &Policy::default(), limits);
    assert_eq!(bytes, None);
    assert_eq!(first(&report), invalid("too_large", "", 2, None, "20"));
    let (report, bytes) = played_under(
        "{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"A\"}\n{\"op\":\"save\"}",
        None,
        &Policy::default(),
        WriteLimits {
            max_line_bytes: 28,
            ..limits
        },
    );
    assert_eq!(report["ok"], true);
    assert!(bytes.is_some());
}

#[test]
fn a_line_is_at_most_1_mib_unless_the_limit_is_set() {
    assert_eq!(WriteLimits::DEFAULT_MAX_LINE_BYTES, 1 << 20);
    assert_eq!(WriteLimits::default().max_line_bytes, 1 << 20);
    // A `save` padded with spaces to the limit is read, and to one byte past
    // it is not.
    let padded = |len: usize| {
        let save = r#"{"op":"save"}"#;
        format!("{save}{}", " ".repeat(len - save.len()))
    };
    let ops = |len: usize| {
        format!(
            "{{\"op\":\"create\"}}\n{{\"op\":\"addSheet\",\"name\":\"A\"}}\n{}\n",
            padded(len)
        )
    };
    let (report, bytes) = played(&ops(1 << 20), None);
    assert_eq!(report["ok"], true);
    assert!(bytes.is_some());
    let (report, bytes) = played(&ops((1 << 20) + 1), None);
    assert_eq!(bytes, None);
    assert_eq!(first(&report), invalid("too_large", "", 3, None, "1048576"));
}

#[test]
fn a_policy_that_fails_on_warnings_makes_every_result_strict_from_the_start() {
    let policy = Policy::read(Input::Bytes(br#"{"failOn":"warn"}"#)).unwrap();
    assert_eq!(policy.fail_on(), Some(FailOn::Warn));
    let (report, _) = played_under("", None, &policy, WriteLimits::default());
    assert_eq!(report["failOn"], "warn");
    let (report, _) = played("", None);
    assert_eq!(report["failOn"], "error");
}

#[test]
fn the_rules_of_an_op_that_are_not_valid_are_reported_at_the_op_that_gave_them() {
    let ops = "\n{\"op\":\"create\",\"rules\":{\"nope\":1,\"failOn\":\"warn\",\"targets\":[\"excel 2020\"]}}\n";
    let (report, bytes) = played(ops, None);
    assert_eq!(bytes, None);
    assert_eq!(report["ok"], false);
    assert_eq!(report["failOn"], "warn");
    assert_eq!(report["counts"]["error"], 2);
    let listed = report["diagnostics"].as_array().unwrap();
    let codes: Vec<&str> = listed.iter().map(|d| d["code"].as_str().unwrap()).collect();
    assert_eq!(codes, ["rules_invalid", "target_invalid"]);
    for diagnostic in listed {
        assert_eq!(diagnostic["location"]["line"], 2);
        assert_eq!(diagnostic["location"]["pointer"], "/rules");
    }
    assert_eq!(listed[0]["args"]["key"], "nope");
    assert_eq!(listed[0]["args"]["reason"], "unknown_key");
}

#[test]
fn the_rules_of_open_are_read_before_the_input_is_opened() {
    let ops = "{\"op\":\"open\",\"rules\":{\"nope\":1}}\n";
    let (report, bytes) = played(ops, Some(b"not a zip"));
    assert_eq!(bytes, None);
    assert_eq!(report["diagnostics"][0]["code"], "rules_invalid");
    assert_eq!(report["diagnostics"][0]["location"]["line"], 1);
}

#[test]
fn rules_that_fail_on_warnings_make_the_result_strict() {
    let ops = format!("{{\"op\":\"open\",\"rules\":{{\"failOn\":\"warn\"}}}}\n{MODIFIED}\n");
    let (report, bytes) = played(&ops, Some(&table()));
    assert_eq!(report["failOn"], "warn");
    assert_eq!(report["ok"], true);
    assert!(bytes.is_some());
}

#[test]
fn an_input_that_is_no_zip_is_the_diagnostics_of_the_package_and_nothing_is_written() {
    let ops = format!("{{\"op\":\"open\"}}\n{MODIFIED}\n");
    let (report, bytes) = played(&ops, Some(b"this is not a zip"));
    assert_eq!(bytes, None);
    assert_eq!(report["ok"], false);
    assert_eq!(report["error"], Value::Null);
    assert!(report["counts"]["error"].as_u64().unwrap() >= 1);
}

#[test]
fn created_on_an_opened_workbook_is_refused_at_its_key() {
    let ops = "{\"op\":\"open\"}\n{\"op\":\"save\",\"properties\":{\"created\":\"2026-01-01T00:00:00Z\"}}\n";
    let (report, bytes) = played(ops, Some(&table()));
    assert_eq!(bytes, None);
    assert_eq!(
        first(&report),
        invalid(
            "created_on_open",
            "save",
            2,
            Some("/properties/created"),
            ""
        )
    );
}

/// A request over `ops` and a policy of the defaults.
fn request<'a>(
    ops: &'a mut dyn BufRead,
    salt: &'a mut dyn FnMut() -> io::Result<[u8; 16]>,
) -> WriteRequest<'a> {
    static POLICY: std::sync::OnceLock<Policy> = std::sync::OnceLock::new();
    WriteRequest {
        ops,
        policy: POLICY.get_or_init(Policy::default),
        limits: WriteLimits::default(),
        salt,
    }
}

/// A reader that fails on every call.
struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the reader failed"))
    }
}

impl Seek for Broken {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        Err(io::Error::other("the reader failed"))
    }
}

impl BufRead for Broken {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        Err(io::Error::other("the reader failed"))
    }

    fn consume(&mut self, _: usize) {}
}

fn error_of(report: &crate::WriteReport) -> (bool, String) {
    let error = report.error.as_ref().unwrap();
    assert_eq!(error.code, "io");
    (report.ok, error.message.clone())
}

#[test]
fn ops_that_cannot_be_read_are_an_io_error_of_the_report() {
    let mut salt = || Ok([0; 16]);
    let mut broken = Broken;
    let request = request(&mut broken, &mut salt);
    let done = run(request, None, Sink::Bytes(&mut MemorySpools));
    assert_eq!(
        error_of(&done.report),
        (
            false,
            String::from("the ops could not be read: the reader failed")
        )
    );
    assert_eq!(done.bytes, None);
}

#[test]
fn an_input_that_cannot_be_read_is_an_io_error_of_the_report() {
    let mut ops = Cursor::new(&b"{\"op\":\"open\"}\n"[..]);
    let mut salt = || Ok([0; 16]);
    let opener: Opener<'_> = Box::new(|_| Ok((Baseline::empty(), Box::new(Broken) as Reader<'_>)));
    let done = run(
        request(&mut ops, &mut salt),
        Some(opener),
        Sink::Bytes(&mut MemorySpools),
    );
    let (ok, message) = error_of(&done.report);
    assert!(!ok);
    assert!(
        message.starts_with("the package could not be read: "),
        "{message}"
    );
    assert!(message.contains("the reader failed"), "{message}");
}

#[test]
fn an_input_that_fails_at_length_has_it_whole_in_the_detail() {
    let mut ops = Cursor::new(&b"{\"op\":\"open\"}\n"[..]);
    let mut salt = || Ok([0; 16]);
    let opener: Opener<'_> =
        Box::new(|_| Ok((Baseline::empty(), Box::new(LongGone) as Reader<'_>)));
    let done = run(
        request(&mut ops, &mut salt),
        Some(opener),
        Sink::Bytes(&mut MemorySpools),
    );
    assert_said_at_length(
        &done.report.error.unwrap(),
        "the package could not be read: reading the package failed: ",
    );
}

#[test]
fn an_input_that_cannot_be_opened_is_the_failure_the_opener_gives() {
    let mut ops = Cursor::new(&b"{\"op\":\"open\"}\n"[..]);
    let mut salt = || Ok([0; 16]);
    let opener: Opener<'_> = Box::new(|_| Err(Stop::io(String::from("no such file"))));
    let done = run(
        request(&mut ops, &mut salt),
        Some(opener),
        Sink::Bytes(&mut MemorySpools),
    );
    assert_eq!(
        error_of(&done.report),
        (false, String::from("no such file"))
    );
}

#[test]
fn an_input_whose_findings_cannot_be_computed_is_the_report_the_opener_gives() {
    let mut ops = Cursor::new(&b"{\"op\":\"open\"}\n"[..]);
    let mut salt = || Ok([0; 16]);
    let report = Report::io_failure(Failure::io(String::from("no findings")), FailOn::Warn);
    let opener: Opener<'_> = Box::new(|_| Err(Stop::baseline(report)));
    let done = run(
        request(&mut ops, &mut salt),
        Some(opener),
        Sink::Bytes(&mut MemorySpools),
    );
    assert_eq!(
        done.report.to_json().unwrap(),
        concat!(
            r#"{"ok":false,"failOn":"warn","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"#,
            r#""error":{"code":"io","message":"no findings","detail":null},"diagnostics":[],"#,
            r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#
        )
    );
    assert_eq!(done.bytes, None);
}

#[test]
fn the_fault_that_ends_the_session_is_listed_after_the_diagnostics_limit_is_reached() {
    let policy = Policy::read(Input::Bytes(br#"{"maxDiagnostics":1}"#)).unwrap();
    let ops = "{\"op\":\"open\"}\n{\"op\":\"save\",\"properties\":{\"modified\":\"x\"}}\n";
    let input = with_an_error_found_on_open();
    let (report, bytes) = played_under(ops, Some(&input), &policy, WriteLimits::default());
    assert_eq!(bytes, None);
    assert_eq!(report["ok"], false, "{report}");
    let found = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|found| found["code"] == "op_invalid")
        .unwrap_or_else(|| panic!("no op_invalid in {report}"));
    assert_eq!(found["args"]["reason"], "not_date");
    assert_eq!(found["location"]["line"], 2);
    assert_eq!(found["location"]["pointer"], "/properties/modified");
    assert_ne!(report["diagnostics"][0]["code"], "op_invalid");
    // The notice is last, the fault that ended the session is right before it,
    // and the notice counts what opening dropped, not that fault.
    let (full, _) = played_under(
        ops,
        Some(&input),
        &Policy::default(),
        WriteLimits::default(),
    );
    let found_on_open = full["diagnostics"].as_array().unwrap().len() - 1;
    let listed = report["diagnostics"].as_array().unwrap();
    let notice = &listed[listed.len() - 1];
    assert_eq!(notice["code"], "diagnostics_truncated", "{report}");
    assert_eq!(notice["args"]["limit"], 1);
    assert_eq!(notice["args"]["dropped"], found_on_open - 1);
    assert_eq!(listed[listed.len() - 2]["code"], "op_invalid", "{report}");
}

#[test]
fn a_refused_save_is_listed_after_the_diagnostics_limit_is_reached() {
    let kind =
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
    let office =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
    let main = rels(&format!(
        r#"<Relationship Id="rId1" Type="{office}" Target="xl/workbook.xml"/><Relationship Id="rId2" Type="{kind}" Target="https://example.com/core.xml" TargetMode="External"/>"#
    ));
    let input = package(&[
        ("_rels/.rels", &main),
        ("xl/workbook.xml", "<workbook/>"),
        ("xl/unknown.bin", "x"),
    ]);
    let policy = Policy::read(Input::Bytes(br#"{"maxDiagnostics":1}"#)).unwrap();
    let ops = format!("{{\"op\":\"open\"}}\n{MODIFIED}\n");
    let (report, bytes) = played_under(&ops, Some(&input), &policy, WriteLimits::default());
    assert_eq!(bytes, None);
    let listed = report["diagnostics"].as_array().unwrap();
    assert_eq!(listed.len(), 3, "{report}");
    assert_eq!(listed[1]["code"], "op_refused", "{report}");
    assert_eq!(listed[1]["args"]["reason"], "core_properties_external");
    assert_eq!(listed[2]["code"], "diagnostics_truncated", "{report}");
    assert!(
        listed[2]["args"]["dropped"].as_u64().unwrap() >= 1,
        "{report}"
    );
}
