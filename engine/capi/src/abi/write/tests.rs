//! Unit tests for the write entry points: the null-argument refusals, the
//! chunks of the empty input, a path that is not UTF-8, the close of a
//! handle that was not finished, and the refusal of every call but the close
//! after a panic.

use super::{
    xlsx_graft_write_bytes, xlsx_graft_write_close, xlsx_graft_write_finish, xlsx_graft_write_path,
    xlsx_graft_write_result, xlsx_graft_write_send, xlsx_graft_write_workbook,
};
use crate::status::*;
use crate::write::XlsxGraftWrite;
use crate::write::feed::{Done, Feed};
use std::ptr;

/// A handle of a session in memory.
fn handle() -> *mut XlsxGraftWrite {
    let mut write = ptr::null_mut();
    // SAFETY: no pointer but `write`, a writable slot, is read.
    let status = unsafe { xlsx_graft_write_bytes(ptr::null(), 0, ptr::null(), 0, &raw mut write) };
    assert_eq!(status, XLSX_GRAFT_OK);
    write
}

#[test]
fn a_null_pointer_that_must_not_be_null_is_refused_and_nothing_is_written() {
    let mut out: *mut XlsxGraftWrite = ptr::null_mut();
    let some = b"x".as_ptr();
    // SAFETY: each call's out pointer is a writable slot or the null one
    // under test, and each other pointer is null with a length, or alive.
    let statuses = unsafe {
        [
            xlsx_graft_write_path(ptr::null(), 0, ptr::null(), 1, ptr::null(), 0, &raw mut out),
            xlsx_graft_write_path(ptr::null(), 1, some, 1, ptr::null(), 0, &raw mut out),
            xlsx_graft_write_path(ptr::null(), 0, some, 1, ptr::null(), 1, &raw mut out),
            xlsx_graft_write_path(ptr::null(), 0, some, 1, ptr::null(), 0, ptr::null_mut()),
            xlsx_graft_write_bytes(ptr::null(), 1, ptr::null(), 0, &raw mut out),
            xlsx_graft_write_bytes(some, 1, ptr::null(), 1, &raw mut out),
            xlsx_graft_write_bytes(some, 1, ptr::null(), 0, ptr::null_mut()),
        ]
    };
    assert_eq!(statuses, [XLSX_GRAFT_ERR_NULL_ARG; 7]);
    assert!(out.is_null());
    let write = handle();
    let (mut p, mut len) = (ptr::null(), 0);
    // SAFETY: the null handle and null out pointers are what is tested; a
    // call that refuses a null pointer reads nothing else.
    let statuses = unsafe {
        [
            xlsx_graft_write_send(ptr::null_mut(), some, 1),
            xlsx_graft_write_send(write, ptr::null(), 1),
            xlsx_graft_write_finish(ptr::null_mut()),
            xlsx_graft_write_result(ptr::null(), &raw mut p, &raw mut len),
            xlsx_graft_write_result(write, ptr::null_mut(), &raw mut len),
            xlsx_graft_write_result(write, &raw mut p, ptr::null_mut()),
            xlsx_graft_write_workbook(ptr::null(), &raw mut p, &raw mut len),
            xlsx_graft_write_workbook(write, ptr::null_mut(), &raw mut len),
            xlsx_graft_write_workbook(write, &raw mut p, ptr::null_mut()),
        ]
    };
    assert_eq!(statuses, [XLSX_GRAFT_ERR_NULL_ARG; 9]);
    // SAFETY: `write` is a live handle, closed once.
    assert_eq!(unsafe { xlsx_graft_write_close(write) }, XLSX_GRAFT_OK);
}

#[test]
fn a_null_chunk_with_a_length_of_0_is_an_empty_chunk() {
    let write = handle();
    // SAFETY: a null chunk of no bytes is allowed; `write` is live.
    let status = unsafe { xlsx_graft_write_send(write, ptr::null(), 0) };
    assert_eq!(status, XLSX_GRAFT_OK);
    // SAFETY: `write` is a live handle, closed once.
    assert_eq!(unsafe { xlsx_graft_write_close(write) }, XLSX_GRAFT_OK);
}

#[test]
fn a_path_that_is_not_utf8_is_refused_and_no_handle_is_written() {
    let bad = [0xff_u8];
    let ok = b"out.xlsx";
    let mut out: *mut XlsxGraftWrite = ptr::null_mut();
    // SAFETY: the bytes are alive for the call, `out` a writable slot.
    let statuses = unsafe {
        [
            xlsx_graft_write_path(
                bad.as_ptr(),
                1,
                ok.as_ptr(),
                ok.len(),
                ptr::null(),
                0,
                &raw mut out,
            ),
            xlsx_graft_write_path(
                ptr::null(),
                0,
                bad.as_ptr(),
                1,
                ptr::null(),
                0,
                &raw mut out,
            ),
        ]
    };
    assert_eq!(statuses, [XLSX_GRAFT_ERR_INVALID_ARG; 2]);
    assert!(out.is_null());
}

#[test]
fn a_session_closed_before_finish_writes_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let text = output.to_str().unwrap();
    let mut write = ptr::null_mut();
    // SAFETY: the path is alive for the call, `write` a writable slot.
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
    let ops = b"{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"A\"}\n{\"op\":\"save\"}\n";
    // SAFETY: `write` is live, the ops alive for the call.
    let status = unsafe { xlsx_graft_write_send(write, ops.as_ptr(), ops.len()) };
    assert_eq!(status, XLSX_GRAFT_OK);
    // SAFETY: `write` is a live handle, closed once.
    assert_eq!(unsafe { xlsx_graft_write_close(write) }, XLSX_GRAFT_OK);
    assert!(!output.exists());
}

#[test]
fn a_panic_on_a_handle_refuses_every_later_call_but_its_close() {
    let feed = Feed::start(|_ops| -> Done { panic!("boom") }).unwrap();
    let write = Box::into_raw(Box::new(XlsxGraftWrite::taking(feed)));
    let (mut p, mut len) = (ptr::null(), 0);
    // SAFETY: `write` is a live handle; the out pointers are writable slots.
    unsafe {
        assert_eq!(xlsx_graft_write_finish(write), XLSX_GRAFT_ERR_PANIC);
        assert_eq!(
            xlsx_graft_write_send(write, b"x".as_ptr(), 1),
            XLSX_GRAFT_ERR_PANIC
        );
        assert_eq!(xlsx_graft_write_finish(write), XLSX_GRAFT_ERR_PANIC);
        assert_eq!(
            xlsx_graft_write_result(write, &raw mut p, &raw mut len),
            XLSX_GRAFT_ERR_PANIC
        );
        assert_eq!(
            xlsx_graft_write_workbook(write, &raw mut p, &raw mut len),
            XLSX_GRAFT_ERR_PANIC
        );
        assert_eq!(xlsx_graft_write_close(write), XLSX_GRAFT_OK);
    }
    assert!(p.is_null());
}

#[test]
fn a_panic_of_the_sessions_thread_found_by_a_send_refuses_every_later_call_but_its_close() {
    let feed = Feed::start(|_ops| -> Done { panic!("boom") }).unwrap();
    let write = Box::into_raw(Box::new(XlsxGraftWrite::taking(feed)));
    let (mut p, mut len) = (ptr::null(), 0);
    // SAFETY: `write` is a live handle; the out pointers are writable slots.
    unsafe {
        assert_eq!(
            xlsx_graft_write_send(write, b"x".as_ptr(), 1),
            XLSX_GRAFT_ERR_PANIC
        );
        assert_eq!(
            xlsx_graft_write_send(write, b"x".as_ptr(), 1),
            XLSX_GRAFT_ERR_PANIC
        );
        assert_eq!(xlsx_graft_write_finish(write), XLSX_GRAFT_ERR_PANIC);
        assert_eq!(
            xlsx_graft_write_result(write, &raw mut p, &raw mut len),
            XLSX_GRAFT_ERR_PANIC
        );
        assert_eq!(
            xlsx_graft_write_workbook(write, &raw mut p, &raw mut len),
            XLSX_GRAFT_ERR_PANIC
        );
        assert_eq!(xlsx_graft_write_close(write), XLSX_GRAFT_OK);
    }
}

#[test]
fn an_input_workbook_in_bytes_is_copied_and_opened() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/table.xlsx"
    ))
    .unwrap();
    let mut write = ptr::null_mut();
    // SAFETY: the bytes are alive for the call, `write` a writable slot.
    let status = unsafe {
        xlsx_graft_write_bytes(data.as_ptr(), data.len(), ptr::null(), 0, &raw mut write)
    };
    assert_eq!(status, XLSX_GRAFT_OK);
    drop(data);
    let ops = b"{\"op\":\"open\"}\n{\"op\":\"save\"}\n";
    let (mut p, mut len) = (ptr::null(), 0);
    // SAFETY: `write` is a live handle, the ops and out slots alive for the calls.
    let statuses = unsafe {
        [
            xlsx_graft_write_send(write, ops.as_ptr(), ops.len()),
            xlsx_graft_write_finish(write),
            xlsx_graft_write_workbook(write, &raw mut p, &raw mut len),
        ]
    };
    assert_eq!(statuses, [XLSX_GRAFT_OK; 3]);
    assert!(!p.is_null() && len > 2);
    // SAFETY: `write` is a live handle, closed once.
    assert_eq!(unsafe { xlsx_graft_write_close(write) }, XLSX_GRAFT_OK);
}
