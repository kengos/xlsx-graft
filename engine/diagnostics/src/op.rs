//! The messages of `op_invalid` and `op_refused`. The reasons are in
//! `reason/op.rs`.

use crate::{Echo, OpReason, OpRefusal};

/// The message of `op_invalid` for `reason`, with `hint` as the reason
/// defines it and `op` the name the line writes for its op. Where the op is,
/// is the diagnostic's location.
pub(crate) fn invalid_message(reason: OpReason, op: &Echo, hint: &Echo) -> String {
    match reason {
        OpReason::TooLarge => format!("the line is longer than the {hint} bytes an op may take"),
        OpReason::Malformed => format!("the line is not JSON ({hint})"),
        OpReason::NotObject => String::from("the op is not a JSON object"),
        OpReason::Required => format!("the op has no `{hint}`"),
        OpReason::UnknownKey if hint.as_str().is_empty() => {
            String::from("the op has a key it does not take")
        }
        OpReason::UnknownKey => {
            format!("the op has a key it does not take; did you mean `{hint}`?")
        }
        OpReason::WrongType => format!("the op has a value that is not {hint}"),
        OpReason::OutOfRange => {
            format!("the op has a value that is out of range; it must be {hint}")
        }
        OpReason::NotDate => format!("the op has a date that is not written as {hint}"),
        OpReason::UnknownValue if hint.as_str().is_empty() => {
            format!("the op `{op}` is not one the engine takes")
        }
        OpReason::UnknownValue => {
            format!("the op `{op}` is not one the engine takes; did you mean `{hint}`?")
        }
        OpReason::MissingOpen if hint.as_str().is_empty() => {
            String::from("the session does not start with a `create` or `open` op")
        }
        OpReason::MissingOpen => format!(
            "the session does not start with a `create` or `open` op; did you mean `{hint}`?"
        ),
        OpReason::OpenNotFirst => {
            String::from("`create` and `open` may only be the first op of a session")
        }
        OpReason::MissingSave => String::from("the session ends without a `save` op"),
        OpReason::LineAfterSave => {
            String::from("an op follows `save`, which is the last op of a session")
        }
        OpReason::InputGiven => {
            String::from("`create` makes a new workbook, but an input workbook was given")
        }
        OpReason::InputMissing => {
            String::from("`open` edits an input workbook, but none was given")
        }
        OpReason::CreatedOnOpen => String::from(
            "`properties.created` is set on an opened workbook, whose created date is kept",
        ),
    }
}

/// The message of `op_refused` for `reason`, with `hint` as the reason
/// defines it.
pub(crate) fn refused_message(reason: OpRefusal, hint: &Echo) -> String {
    match reason {
        OpRefusal::CorePropertiesExternal => format!(
            "the core properties relationship targets `{hint}`, outside the package, so the dates cannot be written"
        ),
        OpRefusal::RelationshipsUnknown => format!(
            "the relationships of `{hint}` are not all known, so the core properties relationship cannot be added"
        ),
    }
}

#[cfg(test)]
mod tests;
