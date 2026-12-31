//! The salt source of a write session, end to end through the public
//! functions: it is asked only by a `protectSheet` op that gives a password
//! and no salt, and its failure ends the session with an `io` error.

use super::{ADD, CREATE, DATES, ops};
use crate::{Policy, WriteLimits, WriteRequest, write_bytes};
use std::cell::Cell;
use std::io::Cursor;
use xlsx_graft_spool::MemorySpools;

/// The result JSON of the session `lines`, the workbook it wrote, and how
/// many times the salt source was called; the salt source fails.
fn with_a_failing_salt(lines: &[&str]) -> (String, Option<Vec<u8>>, u32) {
    let text = ops(lines);
    let mut reader = Cursor::new(text.as_bytes());
    let calls = Cell::new(0_u32);
    let mut salt = || {
        calls.set(calls.get() + 1);
        Err(std::io::Error::other("no entropy"))
    };
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    let (report, bytes) = write_bytes(request, None, &mut MemorySpools);
    (report.to_json().unwrap(), bytes, calls.get())
}

#[test]
fn a_salt_that_cannot_be_made_ends_the_session_with_an_io_error() {
    let protect = r#"{"op":"protectSheet","sheet":"Sheet1","password":"pw"}"#;
    let (json, bytes, calls) = with_a_failing_salt(&[CREATE, ADD, protect, DATES]);
    assert_eq!(bytes, None);
    assert_eq!(calls, 1);
    assert_eq!(
        json,
        concat!(
            r#"{"ok":false,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"#,
            r#""error":{"code":"io","message":"the salt of a password could not be made: no entropy","detail":null},"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"#,
            r#""stylesPart":null,"sheets":[]}"#,
        )
    );
}

#[test]
fn the_salt_source_is_not_called_when_the_op_gives_a_salt_or_no_password() {
    let given = r#"{"op":"protectSheet","sheet":"Sheet1","password":"pw","salt":"AAAAAAAAAAAAAAAAAAAAAA==","spinCount":1}"#;
    let none = r#"{"op":"protectSheet","sheet":"Sheet1"}"#;
    let (json, bytes, calls) = with_a_failing_salt(&[CREATE, ADD, given, none, DATES]);
    assert_eq!(
        json,
        concat!(
            r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"#,
            r#""error":null,"diagnostics":[],"carriedDiagnostics":[],"#,
            r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
            r#""sheets":[{"name":"Sheet1","added":true,"firstRow":null,"#,
            r#""lastRow":null,"rowsOp":null}]}"#,
        )
    );
    assert!(bytes.is_some());
    assert_eq!(calls, 0);
}
