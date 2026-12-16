//! The write handle's chunks, called through the C ABI's functions: when a
//! send returns, what a chunk that ends inside a line does, what a session
//! that stopped answers, the copy of the input, the close before a finish, and
//! a handle moved between threads.

use super::write::{OK_JSON, OPS, close, create, finish, result, send, without_origin, workbook};
use serde_json::Value;
use std::ptr;
use xlsx_graft_capi::*;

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

/// The result of `OPS` followed by an `addSheet` op in a later chunk.
const LINE_AFTER_SAVE_JSON: &str = concat!(
    r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[{"code":"op_invalid","severity":"error","message":"#,
    r#""an op follows `save`, which is the last op of a session","#,
    r#""args":{"reason":"line_after_save","op":"addSheet","hint":""},"#,
    r#""location":{"line":5},"decidedBy":null,"fix":null}],"#,
    r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#,
);

const CREATE: &str = "{\"op\":\"create\"}\n";
const ADD_SHEET: &str = "{\"op\":\"addSheet\",\"name\":\"A\"}\n";
const BAD_OP: &str = "{\"op\":\"nope\"}\n";

/// The result of the handle as JSON, without the `origin` of each diagnostic.
fn full_result(write: *const XlsxGraftWrite) -> Value {
    let (status, json) = result(write);
    assert_eq!(status, XLSX_GRAFT_OK);
    without_origin(&json)
}

fn expected(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

/// A session over no input that writes the file `output`.
fn create_path(output: &std::path::Path) -> *mut XlsxGraftWrite {
    let text = output.to_str().unwrap();
    let mut write = ptr::null_mut();
    // SAFETY: the output path is alive for the call, `write` a writable slot.
    let status = unsafe {
        xlsx_graft_write_path(
            ptr::null(),
            0,
            text.as_ptr(),
            text.len(),
            ptr::null(),
            0,
            &raw mut write,
        )
    };
    assert_eq!(status, XLSX_GRAFT_OK);
    write
}

#[test]
fn a_chunk_that_holds_an_op_that_is_not_valid_stops_the_session_at_once() {
    let (_, write) = create("");
    assert_eq!(
        send(write, "{\"op\":\"addSheet\"}\n"),
        XLSX_GRAFT_ERR_WRITE_ENDED
    );
    assert_eq!(send(write, OPS), XLSX_GRAFT_ERR_WRITE_ENDED);
    assert_eq!(send(write, ""), XLSX_GRAFT_ERR_WRITE_ENDED);
    assert_eq!(full_result(write), expected(OP_INVALID_JSON));
    assert_eq!(workbook(write), (XLSX_GRAFT_OK, None));
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    assert_eq!(full_result(write), expected(OP_INVALID_JSON));
    close(write);
}

/// The result counts the lines of the chunks before (the `sheets` stay empty);
/// that the session applied them is checked in the feed's unit tests.
#[test]
fn the_lines_of_the_chunks_before_are_read_when_a_later_chunk_stops_the_session() {
    let (_, write) = create("");
    assert_eq!(send(write, CREATE), XLSX_GRAFT_OK);
    assert_eq!(send(write, ADD_SHEET), XLSX_GRAFT_OK);
    assert_eq!(send(write, BAD_OP), XLSX_GRAFT_ERR_WRITE_ENDED);
    let json = concat!(
        r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
        r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
        r#""diagnostics":[{"code":"op_invalid","severity":"error","message":"#,
        r#""a value of the op `nope` is not one its key takes","#,
        r#""args":{"reason":"unknown_value","op":"nope","hint":""},"#,
        r#""location":{"line":3,"pointer":"/op"},"decidedBy":null,"fix":null}],"#,
        r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#,
    );
    assert_eq!(full_result(write), expected(json));
    close(write);
}

#[test]
fn ops_sent_one_byte_at_a_time_give_the_result_of_the_ops_sent_whole() {
    let (_, write) = create("");
    for byte in OPS.as_bytes() {
        // SAFETY: `write` is a live handle, the byte alive for the call.
        let status = unsafe { xlsx_graft_write_send(write, byte, 1) };
        assert_eq!(status, XLSX_GRAFT_OK);
    }
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    assert_eq!(result(write), (XLSX_GRAFT_OK, OK_JSON.to_owned()));
    assert_eq!(&workbook(write).1.unwrap()[..2], b"PK");
    close(write);
}

#[test]
fn a_line_after_save_in_a_later_chunk_stops_the_session() {
    let (_, write) = create("");
    assert_eq!(send(write, OPS), XLSX_GRAFT_OK);
    assert_eq!(send(write, ADD_SHEET), XLSX_GRAFT_ERR_WRITE_ENDED);
    assert_eq!(full_result(write), expected(LINE_AFTER_SAVE_JSON));
    assert_eq!(workbook(write), (XLSX_GRAFT_OK, None));
    close(write);
}

#[test]
fn a_chunk_of_no_bytes_while_the_session_takes_ops_changes_nothing() {
    let (_, write) = create("");
    assert_eq!(send(write, ""), XLSX_GRAFT_OK);
    assert_eq!(send(write, &OPS[..40]), XLSX_GRAFT_OK);
    assert_eq!(send(write, ""), XLSX_GRAFT_OK);
    assert_eq!(send(write, &OPS[40..]), XLSX_GRAFT_OK);
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    assert_eq!(result(write), (XLSX_GRAFT_OK, OK_JSON.to_owned()));
    close(write);
}

#[test]
fn a_handle_closed_before_finish_writes_no_file_and_leaves_no_temporary_file() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let write = create_path(&output);
    assert_eq!(send(write, OPS), XLSX_GRAFT_OK);
    close(write);
    assert!(!output.exists());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn the_input_bytes_are_copied_when_the_handle_is_made() {
    let mut data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/table.xlsx"
    ))
    .unwrap();
    let mut write = ptr::null_mut();
    // SAFETY: `data` is alive for the call, `write` a writable slot.
    let status = unsafe {
        xlsx_graft_write_bytes(data.as_ptr(), data.len(), ptr::null(), 0, &raw mut write)
    };
    assert_eq!(status, XLSX_GRAFT_OK);
    data.fill(0);
    assert_eq!(
        send(write, "{\"op\":\"open\"}\n{\"op\":\"save\"}\n"),
        XLSX_GRAFT_OK
    );
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    let json = concat!(
        r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
        r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
        r#""diagnostics":[],"carriedDiagnostics":[],"#,
        r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
        r#""sheets":[{"name":"Data","added":false,"firstRow":null,"lastRow":null,"rowsOp":null}]}"#,
    );
    assert_eq!(full_result(write), expected(json));
    assert_eq!(&workbook(write).1.unwrap()[..2], b"PK");
    close(write);
}

#[test]
fn calls_on_one_handle_from_other_threads_one_after_another_work() {
    let (_, write) = create("");
    let address = write as usize;
    let (first, second) = OPS.split_at(70);
    for part in [first, second] {
        std::thread::spawn(move || {
            assert_eq!(send(address as *mut XlsxGraftWrite, part), XLSX_GRAFT_OK);
        })
        .join()
        .unwrap();
    }
    std::thread::spawn(move || assert_eq!(finish(address as *mut XlsxGraftWrite), XLSX_GRAFT_OK))
        .join()
        .unwrap();
    assert_eq!(result(write), (XLSX_GRAFT_OK, OK_JSON.to_owned()));
    std::thread::spawn(move || close(address as *mut XlsxGraftWrite))
        .join()
        .unwrap();
}
