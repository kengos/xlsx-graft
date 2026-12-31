//! `outcome`: which `error` and which `Saved` it returns for each way a save
//! ends.

use super::outcome;
use crate::save::SelfVerifyError;
use crate::support::{assert_said_at_length, long_error};
use xlsx_graft_package::PackageError;
use xlsx_graft_verify::VerifyError;
use xlsx_graft_write::WriteError;

#[test]
fn a_write_error_is_an_io_failure_with_the_writers_message_and_no_saved() {
    let (error, saved) = outcome(Err(SelfVerifyError::Write(WriteError::Unusable)));
    let error = error.unwrap();
    assert_eq!(
        (error.code, error.message),
        (
            "io",
            String::from("an earlier call failed or left a partial entry: the output is not whole")
        )
    );
    assert!(saved.is_none());
}

#[test]
fn a_workbook_that_cannot_be_read_back_is_an_io_failure_whose_message_says_it_could_not_be_read_back()
 {
    let cause = VerifyError::Package(PackageError::Io(std::io::Error::other("it failed")));
    let (error, saved) = outcome(Err(SelfVerifyError::Verify(cause)));
    let error = error.unwrap();
    assert_eq!(error.code, "io");
    assert_eq!(
        error.message,
        "the workbook written could not be read back: reading the package failed: it failed"
    );
    assert!(saved.is_none());
}

#[test]
fn a_workbook_that_was_not_written_is_no_failure_and_no_saved() {
    let (error, saved) = outcome(Ok(None));
    assert!(error.is_none());
    assert!(saved.is_none());
}

#[test]
fn what_the_operating_system_says_at_length_is_whole_in_the_detail() {
    let written = SelfVerifyError::Write(WriteError::Io(long_error()));
    let (error, _) = outcome(Err(written));
    assert_said_at_length(&error.unwrap(), "writing the zip failed: ");
    let cause = VerifyError::Package(PackageError::Io(long_error()));
    let (error, _) = outcome(Err(SelfVerifyError::Verify(cause)));
    assert_said_at_length(
        &error.unwrap(),
        "the workbook written could not be read back: reading the package failed: ",
    );
}
