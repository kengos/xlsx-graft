//! `stop`: a package that cannot be read is a failure of the session, and not a
//! refusal of the op. The refusals are tested from the outside, in
//! `write/tests/note_refused.rs`.

use super::stop;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use std::io;
use xlsx_graft_write::WriteError;
use xlsx_graft_write::notes::NotesError;

#[test]
fn a_package_that_cannot_be_read_is_a_failure() {
    let run = Run {
        line: 2,
        op: "note",
        cuts: Vec::new(),
        formulas: false,
    };
    let error = WriteError::Io(io::Error::other("the disk went away"));
    let Stop::Failed(failure) = stop(&run, NotesError::Write(error)) else {
        panic!("not a failure");
    };
    let text = format!("{failure:?}");
    assert!(text.contains("the disk went away"), "{text}");
}
