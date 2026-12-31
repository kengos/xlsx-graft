//! Unit tests for the feed: the session reads the chunks as one input on its
//! own thread, a send returns when the session asks for more or has stopped,
//! and a feed that is dropped ends the session.

use super::{Done, Feed, Sent};
use crate::status::{XLSX_GRAFT_ERR_IO, XLSX_GRAFT_ERR_PANIC};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use xlsx_graft_host::{FailOn, Failure, WriteReport};

/// A session that ends with `text` as the message of its failure.
fn done(text: String) -> Done {
    Done {
        report: WriteReport::io_failure(Failure::io(text), FailOn::Error),
        workbook: Some(vec![1]),
    }
}

/// The message of the last failure on this thread.
fn thread_message() -> String {
    let (ptr, len) = crate::message::lent();
    // SAFETY: `lent` points at `len` bytes of this thread's message, which
    // nothing replaces before they are copied.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn the_session_reads_the_chunks_in_order_as_one_input() {
    let mut feed = Feed::start(|ops| {
        let mut text = String::new();
        ops.read_to_string(&mut text).unwrap();
        done(text)
    })
    .unwrap();
    assert!(matches!(feed.send(b"{\"op\":"), Ok(Sent::Taken)));
    assert!(matches!(feed.send(b""), Ok(Sent::Taken)));
    assert!(matches!(feed.send(b"\"create\"}\n"), Ok(Sent::Taken)));
    let done = feed.finish().unwrap();
    assert_eq!(done.report.error.unwrap().message, "{\"op\":\"create\"}\n");
    assert_eq!(done.workbook, Some(vec![1]));
}

#[test]
fn a_send_returns_after_the_session_applied_the_line_the_chunk_ends() {
    let applied = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&applied);
    let mut feed = Feed::start(move |ops| {
        let mut line = String::new();
        ops.read_line(&mut line).unwrap();
        seen.store(true, Ordering::SeqCst);
        let mut rest = String::new();
        ops.read_to_string(&mut rest).unwrap();
        done(line + &rest)
    })
    .unwrap();
    assert!(matches!(feed.send(b"first\n"), Ok(Sent::Taken)));
    assert!(applied.load(Ordering::SeqCst));
    assert!(feed.finish().is_ok());
}

#[test]
fn a_session_that_stops_ends_the_send_that_gave_it_the_line() {
    let mut feed = Feed::start(|ops| {
        let mut line = String::new();
        ops.read_line(&mut line).unwrap();
        done(line)
    })
    .unwrap();
    let Ok(Sent::Ended(done)) = feed.send(b"bad\nnext\n") else {
        panic!("the session stopped after one line");
    };
    assert_eq!(done.report.error.unwrap().message, "bad\n");
    assert_eq!(done.workbook, Some(vec![1]));
}

#[test]
fn a_thread_that_cannot_be_started_is_an_io_failure_with_the_reason() {
    let failed = Feed::start_on(
        |_ops| done(String::new()),
        |_job| Err(std::io::Error::other("no more threads")),
    );
    assert_eq!(failed.err(), Some(XLSX_GRAFT_ERR_IO));
    assert_eq!(thread_message(), "no more threads");
}

#[test]
fn a_session_that_panics_is_a_panic_for_the_send_and_for_the_finish() {
    let mut feed = Feed::start(|_ops| -> Done { panic!("stops at once") }).unwrap();
    assert_eq!(feed.send(b"x").err(), Some(XLSX_GRAFT_ERR_PANIC));
    drop(feed);

    let feed = Feed::start(|ops| -> Done {
        ops.fill_buf().unwrap();
        panic!("stops at the end of the ops")
    })
    .unwrap();
    assert_eq!(feed.finish().err(), Some(XLSX_GRAFT_ERR_PANIC));
}

#[test]
fn a_feed_dropped_before_its_finish_waits_until_the_sessions_read_returns_an_error() {
    let failed = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&failed);
    let mut feed = Feed::start(move |ops| {
        let mut text = String::new();
        let read = ops.read_to_string(&mut text);
        // Sleeps before it stores the result, so that the assertion after `drop`
        // fails when `Feed::drop` does not wait for this thread.
        std::thread::sleep(std::time::Duration::from_millis(200));
        seen.store(read.is_err(), Ordering::SeqCst);
        done(text)
    })
    .unwrap();
    assert!(matches!(feed.send(b"{\"op\":"), Ok(Sent::Taken)));
    assert!(!failed.load(Ordering::SeqCst));
    drop(feed);
    assert!(failed.load(Ordering::SeqCst));
}
