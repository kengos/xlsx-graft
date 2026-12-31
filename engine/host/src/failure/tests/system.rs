//! The `error` of the public functions when the operating system says something
//! at length: `message` quotes it short and on one line, `detail` has it whole.

use crate::support::{LongGone, assert_said_at_length, long_error};
use crate::{
    Failure, HostLimits, Input, Policy, SheetRequest, WriteLimits, WriteRequest, describe_sheet,
    prepare, tree, verify, write_bytes,
};
use std::io::{self, BufRead, BufReader, Cursor};
use xlsx_graft_spool::MemorySpools;

#[test]
fn a_workbook_that_cannot_be_read() {
    let prepared = prepare(&Policy::default(), Input::Absent);
    let limits = HostLimits::default();
    let request = SheetRequest::new(None, None, None, None).unwrap();
    let verified = verify(LongGone, &prepared).error.unwrap();
    assert_said_at_length(
        &verified,
        "the package could not be read: reading the package failed: ",
    );
    let failures = [
        tree(LongGone, &limits).error,
        describe_sheet(LongGone, &request, &limits).error,
    ];
    for failure in failures {
        assert_said_at_length(&failure.unwrap(), "the package could not be read: ");
    }
}

/// The failure of the session `ops`, whose salts come from `salt`.
fn written(ops: &mut dyn BufRead, salt: &mut dyn FnMut() -> io::Result<[u8; 16]>) -> Failure {
    let request = WriteRequest {
        ops,
        policy: &Policy::default(),
        limits: WriteLimits::default(),
        salt,
    };
    let (report, _) = write_bytes(request, None, &mut MemorySpools);
    report.error.unwrap()
}

#[test]
fn ops_that_cannot_be_read() {
    let failure = written(&mut BufReader::new(LongGone), &mut || Ok([0; 16]));
    assert_said_at_length(&failure, "the ops could not be read: ");
}

#[test]
fn a_salt_that_cannot_be_made() {
    let ops = concat!(
        "{\"op\":\"create\"}\n",
        "{\"op\":\"addSheet\",\"name\":\"A\"}\n",
        "{\"op\":\"protectSheet\",\"sheet\":\"A\",\"password\":\"pw\"}\n",
    );
    let failure = written(&mut Cursor::new(ops), &mut || Err(long_error()));
    assert_said_at_length(&failure, "the salt of a password could not be made: ");
}
