//! Unit tests for the per-thread reason: the message and the detail.

use super::{failed, kept, lent, lent_detail, refused};
use crate::status::{XLSX_GRAFT_ERR_IO, XLSX_GRAFT_ERR_REQUEST_INVALID};
use xlsx_graft_host::Failure;

/// The bytes `lent` lends, copied out.
fn copied((ptr, len): (*const u8, usize)) -> String {
    // SAFETY: `ptr` points at `len` bytes of this thread's reason, which
    // nothing replaces before they are copied.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// This thread's message and detail, copied out.
fn reason() -> (String, String) {
    (copied(lent()), copied(lent_detail()))
}

/// `message` and `detail` as [`reason`] gives them.
fn pair(message: &str, detail: &str) -> (String, String) {
    (message.to_owned(), detail.to_owned())
}

#[test]
fn a_failure_keeps_its_message_and_is_the_io_status() {
    assert_eq!(failed("disk full"), XLSX_GRAFT_ERR_IO);
    assert_eq!(reason(), pair("disk full", ""));
    failed("gone");
    assert_eq!(reason(), pair("gone", ""));
}

#[test]
fn a_message_that_is_cut_is_whole_in_the_detail() {
    let fits = "x".repeat(200);
    failed(&fits);
    assert_eq!(reason(), pair(&fits, ""));
    let long = format!("{fits}x");
    failed(&long);
    assert_eq!(reason(), pair(&format!("{fits}…"), &long));
    failed("disk\nfull");
    assert_eq!(reason(), pair("diskfull", "disk\nfull"));
}

#[test]
fn the_reason_of_a_failure_of_the_host_is_kept_as_it_is() {
    let failure = Failure::io_quoting("a\nb", |path| format!("{path} is gone"));
    assert_eq!(kept(failure), XLSX_GRAFT_ERR_IO);
    assert_eq!(reason(), pair("ab is gone", "a\nb is gone"));
}

#[test]
fn the_next_failure_takes_the_detail_away() {
    failed("disk\nfull");
    failed("gone");
    assert_eq!(reason(), pair("gone", ""));
    failed("disk\nfull");
    refused("not a range");
    assert_eq!(reason(), pair("not a range", ""));
}

#[test]
fn a_refused_request_keeps_its_message_and_is_the_request_invalid_status() {
    assert_eq!(refused("not a range"), XLSX_GRAFT_ERR_REQUEST_INVALID);
    assert_eq!(reason(), pair("not a range", ""));
    failed("disk full");
    assert_eq!(reason(), pair("disk full", ""));
}

#[test]
fn each_thread_has_a_reason_of_its_own() {
    failed("he\nre");
    let there = std::thread::spawn(reason).join().unwrap();
    assert_eq!(reason(), pair("here", "he\nre"));
    assert_eq!(there, pair("", ""));
}
