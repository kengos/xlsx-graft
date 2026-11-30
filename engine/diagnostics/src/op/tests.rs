//! Unit tests for the message of `op_invalid` and `op_refused` for each
//! reason.

use super::{invalid_message, refused_message};
use crate::Echo;
use crate::{OpReason, OpRefusal};

#[test]
fn every_op_reason_has_a_sentence_that_uses_its_hint_where_it_has_one() {
    use OpReason::*;
    let said = |reason, hint: &str| invalid_message(reason, &Echo::new(""), &Echo::new(hint));
    assert_eq!(
        said(TooLarge, "1024"),
        "the line is longer than the 1024 bytes an op may take"
    );
    assert_eq!(
        said(Malformed, "column 7"),
        "the line is not JSON (column 7)"
    );
    assert_eq!(said(NotObject, ""), "the op is not a JSON object");
    assert_eq!(said(Required, "op"), "the op has no `op`");
    assert_eq!(said(UnknownKey, ""), "the op has a key it does not take");
    assert_eq!(
        said(UnknownKey, "rowHeight"),
        "the op has a key it does not take; did you mean `rowHeight`?"
    );
    assert_eq!(
        said(WrongType, "a string"),
        "the op has a value that is not a string"
    );
    assert_eq!(
        said(OutOfRange, "1 to 409"),
        "the op has a value that is out of range; it must be 1 to 409"
    );
    assert_eq!(
        said(NotDate, "YYYY-MM-DDThh:mm:ssZ"),
        "the op has a date that is not written as YYYY-MM-DDThh:mm:ssZ"
    );
    assert_eq!(
        invalid_message(UnknownValue, &Echo::new("addSheet"), &Echo::new("")),
        "the op `addSheet` is not one the engine takes"
    );
    assert_eq!(
        invalid_message(UnknownValue, &Echo::new("save_"), &Echo::new("save")),
        "the op `save_` is not one the engine takes; did you mean `save`?"
    );
    assert_eq!(
        said(MissingOpen, ""),
        "the session does not start with a `create` or `open` op"
    );
    assert_eq!(
        said(MissingOpen, "open"),
        "the session does not start with a `create` or `open` op; did you mean `open`?"
    );
    assert_eq!(
        said(OpenNotFirst, ""),
        "`create` and `open` may only be the first op of a session"
    );
    assert_eq!(
        said(MissingSave, ""),
        "the session ends without a `save` op"
    );
    assert_eq!(
        said(LineAfterSave, ""),
        "an op follows `save`, which is the last op of a session"
    );
    assert_eq!(
        said(InputGiven, ""),
        "`create` makes a new workbook, but an input workbook was given"
    );
    assert_eq!(
        said(InputMissing, ""),
        "`open` edits an input workbook, but none was given"
    );
    assert_eq!(
        said(CreatedOnOpen, ""),
        "`properties.created` is set on an opened workbook, whose created date is kept"
    );
}

#[test]
fn every_op_refusal_has_a_sentence_that_names_what_the_engine_found() {
    let said = |reason, hint: &str| refused_message(reason, &Echo::new(hint));
    assert_eq!(
        said(
            OpRefusal::CorePropertiesExternal,
            "http://example.com/core.xml"
        ),
        "the core properties relationship targets `http://example.com/core.xml`, outside the package, so the dates cannot be written"
    );
    assert_eq!(
        said(OpRefusal::RelationshipsUnknown, "/_rels/.rels"),
        "the relationships of `/_rels/.rels` are not all known, so the core properties relationship cannot be added"
    );
}
