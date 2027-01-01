//! The messages of the refusals about a link, one function for each reason.

use crate::{Echo, OptionalNumber};

pub(super) fn overlap(hint: &Echo) -> String {
    format!("the range shares a cell with the link of `{hint}`")
}

pub(super) fn sheet_deleted() -> String {
    String::from("a later op deleted the sheet the link goes to")
}

pub(super) fn too_many(max: OptionalNumber) -> String {
    format!("the sheet or the session would have more than {max} links")
}

pub(super) fn too_large(max: OptionalNumber) -> String {
    format!("the links of the session would take more than {max} bytes")
}
