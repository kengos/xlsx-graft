//! Unit tests for the text form of a write session's result.

use super::WriteText;
use std::path::Path;
use xlsx_graft_host::{FailOn, WriteReport};

#[test]
fn the_text_says_whether_the_session_was_ok() {
    let report = WriteReport::io_failure(String::from("it failed"), FailOn::Error);
    assert_eq!(
        WriteText {
            report: &report,
            output: Path::new("out.xlsx"),
        }
        .to_string(),
        "not ok\n"
    );
}
