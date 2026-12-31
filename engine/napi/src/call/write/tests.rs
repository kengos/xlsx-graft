//! Unit tests for the write calls: a session in memory and one that writes a
//! file, a handle that was not made, one that has stopped, and every call
//! after the close.

use super::Write;
use xlsx_graft_capi::{
    XLSX_GRAFT_ERR_INVALID_ARG, XLSX_GRAFT_ERR_IO, XLSX_GRAFT_ERR_NULL_ARG, XLSX_GRAFT_ERR_PANIC,
    XLSX_GRAFT_ERR_WRITE_ENDED, XLSX_GRAFT_OK,
};

const OPS: &str = concat!(
    r#"{"op":"create"}"#,
    "\n",
    r#"{"op":"addSheet","name":"Sheet1"}"#,
    "\n",
    r#"{"op":"rows","sheet":"Sheet1","rows":[{"cells":["a",1]}]}"#,
    "\n",
    r#"{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}"#,
    "\n",
);

const OK_JSON: &str = concat!(
    r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[],"carriedDiagnostics":[],"#,
    r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
    r#""sheets":[{"name":"Sheet1","added":true,"firstRow":1,"lastRow":1,"rowsOp":null}]}"#,
);

/// The result of opening `fixtures/table.xlsx` and saving it.
const OPEN_JSON: &str = concat!(
    r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[],"carriedDiagnostics":[],"#,
    r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
    r#""sheets":[{"name":"Data","added":false,"firstRow":null,"lastRow":null,"rowsOp":null}]}"#,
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

/// `json` without the `"origin"` member of each diagnostic, which names a
/// line of the engine's source.
fn without_origin(json: &str) -> String {
    let mut rest = json;
    let mut out = String::new();
    while let Some(start) = rest.find(r#","origin":""#) {
        out.push_str(&rest[..start]);
        let value = &rest[start + r#","origin":""#.len()..];
        rest = &value[value.find('"').unwrap() + 1..];
    }
    out.push_str(rest);
    out
}

#[test]
fn a_session_in_memory_gives_its_result_and_workbook_at_finish() {
    let mut write = Write::bytes(None, "{}");
    assert_eq!((write.status, &write.message), (XLSX_GRAFT_OK, &None));
    let (first, second) = OPS.split_at(70);
    assert_eq!(write.send(first.as_bytes()), XLSX_GRAFT_OK);
    assert_eq!(write.send(second.as_bytes()), XLSX_GRAFT_OK);
    let finished = write.finish();
    assert_eq!(finished.status, XLSX_GRAFT_OK);
    assert_eq!(finished.message, None);
    assert_eq!(finished.result.as_deref(), Some(OK_JSON));
    assert_eq!(&finished.workbook.unwrap()[..2], b"PK");
}

#[test]
fn a_session_that_writes_a_file_gives_no_workbook() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let mut write = Write::path(None, output.to_str().unwrap(), "");
    assert_eq!(write.send(OPS.as_bytes()), XLSX_GRAFT_OK);
    let finished = write.finish();
    assert_eq!(finished.result.as_deref(), Some(OK_JSON));
    assert_eq!(finished.workbook, None);
    assert_eq!(&std::fs::read(&output).unwrap()[..2], b"PK");
}

#[test]
fn a_session_opens_the_workbook_it_is_given() {
    let input = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/table.xlsx");
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let mut write = Write::path(Some(input), output.to_str().unwrap(), "");
    write.send(b"{\"op\":\"open\"}\n{\"op\":\"save\"}\n");
    let finished = write.finish();
    assert_eq!(finished.result.as_deref(), Some(OPEN_JSON));
    assert!(output.exists());
}

#[test]
fn a_session_in_memory_opens_the_workbook_bytes_it_is_given() {
    let input = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/table.xlsx"
    ))
    .unwrap();
    let mut write = Write::bytes(Some(&input), "");
    write.send(b"{\"op\":\"open\"}\n{\"op\":\"save\"}\n");
    let finished = write.finish();
    assert_eq!(finished.result.as_deref(), Some(OPEN_JSON));
    assert_eq!(&finished.workbook.unwrap()[..2], b"PK");
}

#[test]
fn options_that_are_not_json_make_no_handle_and_every_call_is_refused() {
    let mut write = Write::bytes(None, "not json");
    assert_eq!(
        (write.status, &write.message),
        (XLSX_GRAFT_ERR_INVALID_ARG, &None)
    );
    assert_eq!(write.send(b"x"), XLSX_GRAFT_ERR_NULL_ARG);
    let finished = write.finish();
    assert_eq!(finished.status, XLSX_GRAFT_ERR_NULL_ARG);
    assert_eq!((finished.result, finished.workbook), (None, None));
}

#[test]
fn a_session_that_has_stopped_refuses_the_chunk_and_still_finishes() {
    let mut write = Write::bytes(None, r#"{"policy":{"maxEntryBytes":0}}"#);
    assert_eq!(write.status, XLSX_GRAFT_OK);
    assert_eq!(write.send(OPS.as_bytes()), XLSX_GRAFT_ERR_WRITE_ENDED);
    let finished = write.finish();
    assert_eq!(finished.status, XLSX_GRAFT_OK);
    assert_eq!(
        without_origin(&finished.result.unwrap()),
        POLICY_INVALID_JSON
    );
    assert_eq!(finished.workbook, None);
}

#[test]
fn finish_and_close_close_the_handle_and_a_second_close_does_nothing() {
    let mut write = Write::bytes(None, "");
    write.finish();
    assert_eq!(write.send(b"x"), XLSX_GRAFT_ERR_NULL_ARG);
    assert_eq!(write.finish().status, XLSX_GRAFT_ERR_NULL_ARG);
    write.close();
    write.close();
    let mut write = Write::bytes(None, "");
    write.close();
    assert_eq!(write.send(b"x"), XLSX_GRAFT_ERR_NULL_ARG);
}

#[test]
fn a_write_dropped_before_its_finish_writes_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let mut write = Write::path(None, output.to_str().unwrap(), "");
    assert_eq!(write.send(OPS.as_bytes()), XLSX_GRAFT_OK);
    drop(write);
    assert!(!output.exists());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn a_chunk_that_stops_the_session_is_refused_and_the_finish_gives_the_result() {
    let mut write = Write::bytes(None, "");
    assert_eq!(
        write.send(b"{\"op\":\"addSheet\"}\n"),
        XLSX_GRAFT_ERR_WRITE_ENDED
    );
    assert_eq!(write.send(OPS.as_bytes()), XLSX_GRAFT_ERR_WRITE_ENDED);
    let finished = write.finish();
    assert_eq!(finished.status, XLSX_GRAFT_OK);
    assert_eq!(without_origin(&finished.result.unwrap()), OP_INVALID_JSON);
    assert_eq!(finished.workbook, None);
}

#[test]
fn a_start_the_host_fails_has_the_reason_of_the_c_abi_whole_in_the_detail() {
    let path = format!("/no/such/{}", "d".repeat(200));
    let book = crate::call::Book::open_path(&path);
    let write = Write::started(XLSX_GRAFT_ERR_IO, std::ptr::null_mut());
    assert!(write.detail.as_ref().unwrap().starts_with(&path));
    assert_eq!(
        (&write.message, &write.detail),
        (&book.message, &book.detail)
    );
    let write = Write::started(XLSX_GRAFT_ERR_PANIC, std::ptr::null_mut());
    assert_eq!((&write.message, &write.detail), (&None, &None));
}
