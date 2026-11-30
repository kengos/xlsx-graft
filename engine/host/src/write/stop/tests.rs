//! `Stop`: the engine's write errors that end a session are `io` failures
//! that say the error.

use super::Stop;
use xlsx_graft_write::WriteError;

#[test]
fn a_write_error_is_an_io_failure_that_says_it() {
    let stop = Stop::from(WriteError::BlankUnreadable);
    assert!(matches!(
        &stop,
        Stop::Failed(failure) if failure.code == "io"
            && failure.message == "the built-in blank workbook could not be opened"
    ));
}
