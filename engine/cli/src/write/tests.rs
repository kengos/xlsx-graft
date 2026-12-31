//! Unit tests for the exit of a write session.

use super::outcome;
use crate::Outcome;
use std::io::Cursor;
use xlsx_graft_host::{FailOn, Failure, Input, WriteReport, WriteSetup, write_bytes};
use xlsx_graft_spool::MemorySpools;

/// The result of a session that creates a workbook, and is ok.
fn ok() -> WriteReport {
    let mut setup = WriteSetup::read(Input::Absent).unwrap();
    let mut ops = Cursor::new(
        &b"{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"A\"}\n{\"op\":\"save\"}\n"[..],
    );
    write_bytes(setup.request(&mut ops), None, &mut MemorySpools).0
}

/// The result of a policy that is not valid: not ok, and no `error`.
fn refused() -> WriteReport {
    *WriteSetup::read(Input::Bytes(br#"{"maxEntryBytes":0}"#)).unwrap_err()
}

#[test]
fn a_result_that_is_ok_is_a_success() {
    assert_eq!(outcome(&ok(), false), Outcome::Success);
}

#[test]
fn a_result_of_a_policy_that_is_not_valid_is_invalid() {
    assert_eq!(outcome(&refused(), true), Outcome::Invalid);
}

#[test]
fn a_file_that_could_not_be_read_is_a_failure() {
    let report = WriteReport::io_failure(Failure::io(String::from("it failed")), FailOn::Error);
    assert_eq!(outcome(&report, false), Outcome::Failure);
}
