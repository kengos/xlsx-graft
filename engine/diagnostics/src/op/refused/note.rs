//! The messages of the refusals about a note, and the one about the texts of
//! links and notes, one function for each reason.

use crate::{Echo, OptionalNumber};

pub(super) fn threaded() -> String {
    String::from("the cell has a threaded comment")
}

pub(super) fn in_strict() -> String {
    String::from("a Strict workbook cannot hold a note")
}

pub(super) fn unsupported(hint: &Echo) -> String {
    format!("a note cannot be added to `{hint}`")
}

pub(super) fn too_many(max: OptionalNumber) -> String {
    format!("the session would add more than {max} notes")
}

pub(super) fn too_large(max: OptionalNumber) -> String {
    format!("the links and notes of the session would take more than {max} bytes")
}
