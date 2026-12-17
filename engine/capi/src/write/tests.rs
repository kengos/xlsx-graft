//! Unit tests for the write handle's logic: the two states, what each call
//! does in each, and the sessions from a path and from bytes.

use super::XlsxGraftWrite;
use super::feed::{Done, Feed};
use crate::status::*;
use serde_json::Value;

/// The fixture workbooks.
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

const CREATE: &str = concat!(
    "{\"op\":\"create\"}\n",
    "{\"op\":\"addSheet\",\"name\":\"A\"}\n",
    "{\"op\":\"save\"}\n",
);

const OPEN: &str = "{\"op\":\"open\"}\n{\"op\":\"save\"}\n";

/// The result of `CREATE`.
const CREATE_JSON: &str = concat!(
    r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[],"carriedDiagnostics":[],"#,
    r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
    r#""sheets":[{"name":"A","added":true,"firstRow":null,"lastRow":null,"rowsOp":null}]}"#,
);

/// The result of `OPEN` over `fixtures/table.xlsx`.
const OPEN_JSON: &str = concat!(
    r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[],"carriedDiagnostics":[],"#,
    r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
    r#""sheets":[{"name":"Data","added":false,"firstRow":null,"lastRow":null,"rowsOp":null}]}"#,
);

/// The result of a session whose first op is not `create` or `open`.
const OP_INVALID_JSON: &str = concat!(
    r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[{"code":"op_invalid","severity":"error","message":"#,
    r#""the session does not start with a `create` or `open` op","#,
    r#""args":{"reason":"missing_open","op":"addSheet","hint":""},"#,
    r#""location":{"line":1,"pointer":"/op"},"decidedBy":null,"fix":null}],"#,
    r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#,
);

/// The result of a policy whose `maxEntryBytes` is 0.
const POLICY_INVALID_JSON: &str = concat!(
    r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[{"code":"policy_invalid","severity":"error","message":"#,
    r#""the policy `maxEntryBytes` is out of range; it must be 1 to 9007199254740991","#,
    r#""args":{"key":"maxEntryBytes","reason":"out_of_range","hint":"1 to 9007199254740991"},"#,
    r#""location":{},"decidedBy":null,"fix":null}],"carriedDiagnostics":[],"#,
    r#""stylesPart":null,"sheets":[]}"#,
);

/// The result of the handle, without the `origin` of each diagnostic, which
/// names a line of the engine's source.
fn result(write: &XlsxGraftWrite) -> Value {
    without_origin(write.result().expect("a result"))
}

/// `json` without the `origin` of each diagnostic.
fn without_origin(json: &str) -> Value {
    let mut value: Value = serde_json::from_str(json).expect("JSON");
    for key in ["diagnostics", "carriedDiagnostics"] {
        for record in value[key].as_array_mut().expect("an array") {
            record.as_object_mut().expect("an object").remove("origin");
        }
    }
    value
}

#[test]
fn a_session_in_memory_returns_its_workbook_once_it_is_finished() {
    let mut write = XlsxGraftWrite::bytes(None, b"").unwrap();
    assert_eq!(write.send(CREATE.as_bytes()), Ok(()));
    assert_eq!(write.finish(), Ok(()));
    assert_eq!(result(&write), without_origin(CREATE_JSON));
    assert_eq!(&write.workbook().unwrap().unwrap()[..2], b"PK");
}

#[test]
fn a_session_in_memory_opens_the_workbook_it_is_given() {
    let data = std::fs::read(format!("{FIXTURES}/table.xlsx")).unwrap();
    let mut write = XlsxGraftWrite::bytes(Some(data), b"{}").unwrap();
    write.send(OPEN.as_bytes()).unwrap();
    write.finish().unwrap();
    assert_eq!(result(&write), without_origin(OPEN_JSON));
    assert!(write.workbook().unwrap().is_some());
}

#[test]
fn a_session_that_writes_a_file_returns_no_workbook() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let output_text = output.to_str().unwrap();
    let mut write = XlsxGraftWrite::path(None, output_text, b"").unwrap();
    write.send(CREATE.as_bytes()).unwrap();
    write.finish().unwrap();
    assert_eq!(result(&write), without_origin(CREATE_JSON));
    assert_eq!(write.workbook(), Ok(None));
    assert_eq!(&std::fs::read(&output).unwrap()[..2], b"PK");

    let edited = folder.path().join("edited.xlsx");
    let input = format!("{FIXTURES}/table.xlsx");
    let mut write = XlsxGraftWrite::path(Some(&input), edited.to_str().unwrap(), b"").unwrap();
    write.send(OPEN.as_bytes()).unwrap();
    write.finish().unwrap();
    assert_eq!(result(&write), without_origin(OPEN_JSON));
    assert!(edited.exists());
}

#[test]
fn a_session_that_does_not_end_in_ok_returns_no_workbook() {
    let mut write = XlsxGraftWrite::bytes(None, b"").unwrap();
    assert_eq!(
        write.send(b"{\"op\":\"addSheet\"}\n"),
        Err(XLSX_GRAFT_ERR_WRITE_ENDED)
    );
    write.finish().unwrap();
    assert_eq!(result(&write), without_origin(OP_INVALID_JSON));
    assert_eq!(write.workbook(), Ok(None));
}

#[test]
fn the_result_and_the_workbook_wait_for_finish_and_finish_is_idempotent() {
    let mut write = XlsxGraftWrite::bytes(None, b"").unwrap();
    assert_eq!(write.result().err(), Some(XLSX_GRAFT_ERR_WRITE_PENDING));
    assert_eq!(write.workbook().err(), Some(XLSX_GRAFT_ERR_WRITE_PENDING));
    write.send(CREATE.as_bytes()).unwrap();
    write.finish().unwrap();
    let json = write.result().unwrap().to_owned();
    assert_eq!(write.finish(), Ok(()));
    assert_eq!(write.result(), Ok(json.as_str()));
    assert_eq!(write.send(b"x"), Err(XLSX_GRAFT_ERR_WRITE_ENDED));
    assert_eq!(write.result(), Ok(json.as_str()));
}

#[test]
fn a_chunk_that_stops_the_session_is_refused_and_the_handle_then_holds_the_result() {
    let mut write = XlsxGraftWrite::bytes(None, b"").unwrap();
    assert_eq!(
        write.send(b"{\"op\":\"addSheet\"}\n"),
        Err(XLSX_GRAFT_ERR_WRITE_ENDED)
    );
    assert_eq!(result(&write), without_origin(OP_INVALID_JSON));
    assert_eq!(write.workbook(), Ok(None));
    assert_eq!(write.send(b""), Err(XLSX_GRAFT_ERR_WRITE_ENDED));
    assert_eq!(
        write.send(CREATE.as_bytes()),
        Err(XLSX_GRAFT_ERR_WRITE_ENDED)
    );
    assert_eq!(write.finish(), Ok(()));
    assert_eq!(result(&write), without_origin(OP_INVALID_JSON));
}

#[test]
fn a_session_whose_thread_panics_is_a_panic_for_the_send_and_for_the_finish() {
    let feed = Feed::start(|_ops| -> Done { panic!("boom") }).unwrap();
    assert_eq!(
        XlsxGraftWrite::taking(feed).send(b"x"),
        Err(XLSX_GRAFT_ERR_PANIC)
    );
    let feed = Feed::start(|_ops| -> Done { panic!("boom") }).unwrap();
    assert_eq!(
        XlsxGraftWrite::taking(feed).finish(),
        Err(XLSX_GRAFT_ERR_PANIC)
    );
}

#[test]
fn a_policy_that_is_not_valid_gives_a_handle_that_has_stopped() {
    let write = XlsxGraftWrite::bytes(None, br#"{"policy":{"maxEntryBytes":0}}"#).unwrap();
    assert_eq!(result(&write), without_origin(POLICY_INVALID_JSON));
    assert_eq!(write.workbook(), Ok(None));
    let mut write = write;
    assert_eq!(
        write.send(CREATE.as_bytes()),
        Err(XLSX_GRAFT_ERR_WRITE_ENDED)
    );
    assert_eq!(write.finish(), Ok(()));
}

#[test]
fn options_that_are_not_an_object_of_the_key_policy_are_refused_for_both_sessions() {
    assert_eq!(
        XlsxGraftWrite::bytes(None, b"[]").err(),
        Some(XLSX_GRAFT_ERR_INVALID_ARG)
    );
    assert_eq!(
        XlsxGraftWrite::path(None, "out.xlsx", b"{\"rules\":{}}").err(),
        Some(XLSX_GRAFT_ERR_INVALID_ARG)
    );
}

#[test]
fn a_poisoned_handle_stays_poisoned() {
    let write = XlsxGraftWrite::bytes(None, b"").unwrap();
    assert!(!write.is_poisoned());
    write.poison();
    assert!(write.is_poisoned());
}
