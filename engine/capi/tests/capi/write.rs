//! The write handle, driven end to end as a binding drives it: a session
//! that returns the workbook in memory, one that writes a file, the handle a
//! policy fault gives, the faults of the options, and the order of calls the
//! handle's states allow.

use serde_json::Value;
use std::ptr;
use xlsx_graft_capi::*;

/// The ops of the session every success case runs.
pub(crate) const OPS: &str = concat!(
    r#"{"op":"create"}"#,
    "\n",
    r#"{"op":"addSheet","name":"Sheet1"}"#,
    "\n",
    r#"{"op":"rows","sheet":"Sheet1","rows":[{"cells":["a",1]}]}"#,
    "\n",
    r#"{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}"#,
    "\n",
);

/// The result of `OPS`.
pub(crate) const OK_JSON: &str = concat!(
    r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[],"carriedDiagnostics":[],"#,
    r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
    r#""sheets":[{"name":"Sheet1","added":true,"firstRow":1,"lastRow":1,"rowsOp":null}]}"#,
);

/// `bytes` as the pointer and the length of an input, as a binding passes it.
pub(crate) fn input(bytes: &[u8]) -> (*const u8, usize) {
    (bytes.as_ptr(), bytes.len())
}

/// A session over no input that returns the workbook in memory, under
/// `options`.
pub(crate) fn create(options: &str) -> (i32, *mut XlsxGraftWrite) {
    let mut write = ptr::null_mut();
    // SAFETY: the options are alive for the call, `write` is a writable slot.
    let status = unsafe {
        xlsx_graft_write_bytes(
            ptr::null(),
            0,
            options.as_ptr(),
            options.len(),
            &raw mut write,
        )
    };
    (status, write)
}

pub(crate) fn send(write: *mut XlsxGraftWrite, chunk: &str) -> i32 {
    let (ptr, len) = input(chunk.as_bytes());
    // SAFETY: `write` is a live handle, the chunk alive for the call.
    unsafe { xlsx_graft_write_send(write, ptr, len) }
}

pub(crate) fn finish(write: *mut XlsxGraftWrite) -> i32 {
    // SAFETY: `write` is a live handle.
    unsafe { xlsx_graft_write_finish(write) }
}

pub(crate) fn close(write: *mut XlsxGraftWrite) {
    // SAFETY: `write` is a live handle, closed once.
    assert_eq!(unsafe { xlsx_graft_write_close(write) }, XLSX_GRAFT_OK);
}

/// What a result or a workbook lent: its status and bytes (none for NULL).
pub(crate) type Lent = (i32, Option<Vec<u8>>);

pub(crate) fn result(write: *const XlsxGraftWrite) -> (i32, String) {
    let (mut ptr, mut len) = (ptr::null(), 0);
    // SAFETY: `write` is a live handle, the out pointers writable slots.
    let status = unsafe { xlsx_graft_write_result(write, &raw mut ptr, &raw mut len) };
    if status != XLSX_GRAFT_OK {
        return (status, String::new());
    }
    // SAFETY: on OK the library lent `len` bytes, alive until the close.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

pub(crate) fn workbook(write: *const XlsxGraftWrite) -> Lent {
    let (mut ptr, mut len) = (ptr::dangling(), 7);
    // SAFETY: `write` is a live handle, the out pointers writable slots.
    let status = unsafe { xlsx_graft_write_workbook(write, &raw mut ptr, &raw mut len) };
    if status != XLSX_GRAFT_OK || ptr.is_null() {
        assert!(status != XLSX_GRAFT_OK || len == 0);
        return (status, None);
    }
    // SAFETY: on OK the library lent `len` bytes, alive until the close.
    (
        status,
        Some(unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()),
    )
}

/// `json` without the `origin` of each diagnostic, which names a line of the
/// engine's source.
pub(crate) fn without_origin(json: &str) -> Value {
    let mut value: Value = serde_json::from_str(json).unwrap();
    for key in ["diagnostics", "carriedDiagnostics"] {
        for record in value[key].as_array_mut().unwrap() {
            record.as_object_mut().unwrap().remove("origin");
        }
    }
    value
}

#[test]
fn a_session_in_memory_gives_its_result_and_the_workbook() {
    let (status, write) = create("");
    assert_eq!(status, XLSX_GRAFT_OK);
    // Chunks that end inside a line.
    let (first, second) = OPS.split_at(70);
    assert_eq!(send(write, first), XLSX_GRAFT_OK);
    assert_eq!(send(write, second), XLSX_GRAFT_OK);
    assert_eq!(send(write, ""), XLSX_GRAFT_OK);
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    assert_eq!(result(write), (XLSX_GRAFT_OK, OK_JSON.to_owned()));
    let (status, book) = workbook(write);
    assert_eq!(status, XLSX_GRAFT_OK);
    assert_eq!(&book.unwrap()[..2], b"PK");
    close(write);
}

#[test]
fn a_session_that_writes_a_file_gives_no_workbook() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let output_text = output.to_str().unwrap();
    let mut write = ptr::null_mut();
    // SAFETY: the output path is alive for the call, `write` a writable slot.
    let status = unsafe {
        xlsx_graft_write_path(
            ptr::null(),
            0,
            output_text.as_ptr(),
            output_text.len(),
            ptr::null(),
            0,
            &raw mut write,
        )
    };
    assert_eq!(status, XLSX_GRAFT_OK);
    assert_eq!(send(write, OPS), XLSX_GRAFT_OK);
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    assert_eq!(result(write), (XLSX_GRAFT_OK, OK_JSON.to_owned()));
    assert_eq!(workbook(write), (XLSX_GRAFT_OK, None));
    close(write);
    assert_eq!(&std::fs::read(&output).unwrap()[..2], b"PK");
}

#[test]
fn a_fault_of_the_policys_value_gives_a_handle_that_has_stopped() {
    let (status, write) = create(r#"{"policy":{"maxEntryBytes":0}}"#);
    assert_eq!(status, XLSX_GRAFT_OK);
    assert_eq!(send(write, OPS), XLSX_GRAFT_ERR_WRITE_ENDED);
    let (status, json) = result(write);
    assert_eq!(status, XLSX_GRAFT_OK);
    let expected: Value = serde_json::from_str(concat!(
        r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
        r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
        r#""diagnostics":[{"code":"policy_invalid","severity":"error","message":"#,
        r#""the policy `maxEntryBytes` is out of range; it must be 1 to 9007199254740991","#,
        r#""args":{"key":"maxEntryBytes","reason":"out_of_range","hint":"1 to 9007199254740991"},"#,
        r#""location":{},"decidedBy":null,"fix":null}],"carriedDiagnostics":[],"#,
        r#""stylesPart":null,"sheets":[]}"#,
    ))
    .unwrap();
    assert_eq!(without_origin(&json), expected);
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    assert_eq!(workbook(write), (XLSX_GRAFT_OK, None));
    close(write);
}

#[test]
fn the_policy_of_the_options_is_the_policy_of_the_session() {
    let (status, write) = create(r#"{"policy":{"failOn":"warn"}}"#);
    assert_eq!(status, XLSX_GRAFT_OK);
    assert_eq!(send(write, OPS), XLSX_GRAFT_OK);
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    let expected = concat!(
        r#"{"ok":true,"failOn":"warn","counts":{"error":0,"warn":0,"notice":0},"#,
        r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
        r#""diagnostics":[],"carriedDiagnostics":[],"#,
        r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
        r#""sheets":[{"name":"Sheet1","added":true,"firstRow":1,"lastRow":1,"rowsOp":null}]}"#,
    );
    assert_eq!(result(write), (XLSX_GRAFT_OK, expected.to_owned()));
    close(write);
}

#[test]
fn options_that_are_not_an_object_of_the_key_policy_are_refused_and_no_handle_is_written() {
    let too_large = format!(r#"{{"policy":{{"x":"{}"}}}}"#, " ".repeat(2 << 20));
    for options in ["[]", r#"{"rules":{}}"#, "not json", "1", &too_large] {
        let (status, write) = create(options);
        assert_eq!(status, XLSX_GRAFT_ERR_INVALID_ARG, "{options:.40}");
        assert!(write.is_null());
    }
    for options in ["", "  ", "null", "{}", r#"{"policy":null}"#] {
        let (status, write) = create(options);
        assert_eq!(status, XLSX_GRAFT_OK, "{options}");
        close(write);
    }
    let not_utf8 = [0xff_u8, 0xfe];
    let mut write = ptr::null_mut();
    // SAFETY: the bytes are alive for the call, `write` is a writable slot.
    let status = unsafe {
        xlsx_graft_write_path(
            ptr::null(),
            0,
            not_utf8.as_ptr(),
            not_utf8.len(),
            ptr::null(),
            0,
            &raw mut write,
        )
    };
    assert_eq!(status, XLSX_GRAFT_ERR_INVALID_ARG);
    assert!(write.is_null());
}

#[test]
fn the_result_waits_for_finish_and_a_stopped_handle_takes_no_more_chunks() {
    let (_, write) = create("");
    assert_eq!(result(write).0, XLSX_GRAFT_ERR_WRITE_PENDING);
    assert_eq!(workbook(write).0, XLSX_GRAFT_ERR_WRITE_PENDING);
    assert_eq!(send(write, OPS), XLSX_GRAFT_OK);
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    assert_eq!(finish(write), XLSX_GRAFT_OK);
    assert_eq!(send(write, "{}\n"), XLSX_GRAFT_ERR_WRITE_ENDED);
    assert_eq!(result(write), (XLSX_GRAFT_OK, OK_JSON.to_owned()));
    close(write);
    // SAFETY: closing NULL does nothing.
    let status = unsafe { xlsx_graft_write_close(ptr::null_mut()) };
    assert_eq!(status, XLSX_GRAFT_OK);
}
