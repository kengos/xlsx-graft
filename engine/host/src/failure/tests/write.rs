//! `of_write`: the `Failure` of each error of the writer.

use super::super::Failure;
use crate::support::{assert_said_at_length, long_error};
use xlsx_graft_diagnostics::Echo;
use xlsx_graft_spool::SpoolError;
use xlsx_graft_write::WriteError;

#[test]
fn what_the_operating_system_says_is_whole_in_the_detail() {
    let zip = Failure::of_write(WriteError::Io(long_error()));
    assert_said_at_length(&zip, "writing the zip failed: ");
    let spool = Failure::of_write(WriteError::Spool(SpoolError::Io(long_error())));
    let before = SpoolError::Io(std::io::Error::other("")).to_string();
    let before = format!("the scratch storage of the zip failed: {before}");
    assert_said_at_length(&spool, &before);
}

/// The errors that quote the name `name` of the workbook.
fn named(name: &str) -> [WriteError; 8] {
    let name = || name.to_owned();
    [
        WriteError::PartMissing { name: name() },
        WriteError::PartExists { name: name() },
        WriteError::PartReserved { name: name() },
        WriteError::RelationshipsUnknown { name: name() },
        WriteError::RelationshipTypeInvalid { rel_type: name() },
        WriteError::RelationshipTargetInvalid { target: name() },
        WriteError::CorePropertiesExternal { target: name() },
        WriteError::MetadataUnreadable { name: name() },
    ]
}

#[test]
fn a_name_of_the_workbook_is_quoted_short_and_is_never_in_the_detail() {
    for name in ["/xl/a.xml".to_owned(), format!("/xl/\n{}", "a".repeat(300))] {
        for error in named(&name) {
            let whole = error.to_string();
            let failure = Failure::of_write(error);
            assert_eq!(failure.code, "io");
            assert_eq!(failure.message, Echo::new(&whole).as_str());
            assert_eq!(failure.detail, None);
        }
    }
    let name = format!("/xl/\n{}", "a".repeat(300));
    let whole = WriteError::PartMissing { name: name.clone() }.to_string();
    let shown: String = whole.chars().filter(|c| *c != '\n').take(200).collect();
    let failure = Failure::of_write(WriteError::PartMissing { name });
    assert_eq!(failure.message, format!("{shown}…"));
}

#[test]
fn a_sentence_of_numbers_and_fixed_words_is_the_message() {
    let errors = [
        (
            WriteError::Unusable,
            "an earlier call failed or left a partial entry: the output is not whole",
        ),
        (
            WriteError::EntryNameTooLong { length: 65_536 },
            "an entry name of 65536 bytes is longer than a zip holds",
        ),
        (
            WriteError::RowOutOfOrder { row: 2, last: 3 },
            "row 2 is not after row 3, the last row pushed",
        ),
    ];
    for (error, message) in errors {
        let failure = Failure::of_write(error);
        assert_eq!((failure.message.as_str(), failure.detail), (message, None));
    }
}
