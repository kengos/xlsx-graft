//! Why a call failed: the message and the detail of an open that failed, for a
//! path that is short, long or of two lines, through the public functions.

use std::ptr;
use xlsx_graft_capi::*;

/// One of the two entry points of the reason of a failure.
type Entry = unsafe extern "C" fn(*mut *const u8, *mut usize) -> i32;

/// What `entry` lends, copied out.
fn lent(entry: Entry) -> String {
    let (mut ptr, mut len) = (ptr::null(), 0);
    // SAFETY: the out pointers are writable slots.
    let status = unsafe { entry(&raw mut ptr, &raw mut len) };
    assert_eq!(status, XLSX_GRAFT_OK);
    assert!(!ptr.is_null());
    // SAFETY: the library lent `len` UTF-8 bytes, alive until the next failure.
    String::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()).unwrap()
}

/// The message and the detail of opening the book at `path`, which is no file.
fn opened(path: &str) -> (String, String) {
    let mut book = ptr::null_mut();
    // SAFETY: the path is alive for the call, `book` a writable slot.
    let status = unsafe { xlsx_graft_book_open_path(path.as_ptr(), path.len(), &raw mut book) };
    assert_eq!((status, book), (XLSX_GRAFT_ERR_IO, ptr::null_mut()));
    (
        lent(xlsx_graft_error_message),
        lent(xlsx_graft_error_detail),
    )
}

const GONE: &str = "No such file or directory (os error 2)";

/// A path of no file, `chars` characters long.
fn missing(chars: usize) -> String {
    format!("/no/such/{}", "d".repeat(chars - 9))
}

#[test]
fn before_any_failure_both_are_empty() {
    let ask = || {
        (
            lent(xlsx_graft_error_message),
            lent(xlsx_graft_error_detail),
        )
    };
    let there = std::thread::spawn(ask).join().unwrap();
    assert_eq!(there, (String::new(), String::new()));
}

#[test]
fn a_path_the_message_cuts_is_whole_in_the_detail_until_the_next_failure() {
    let cases = [
        ("/no/such/a\nb".to_owned(), "/no/such/ab".to_owned()),
        (missing(201), format!("{}…", missing(200))),
    ];
    for (path, quoted) in cases {
        let whole = format!("{path}: {GONE}");
        assert_eq!(opened(&path), (format!("{quoted}: {GONE}"), whole));
        for path in ["/no/such/book.xlsx", &missing(200)] {
            assert_eq!(opened(path), (format!("{path}: {GONE}"), String::new()));
        }
    }
}
