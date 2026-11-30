//! Unit tests for the message of `op_invalid` and `op_refused` for each
//! reason.

use super::{invalid_message, refused_message};
use crate::Echo;
use crate::{OpReason, OpRefusal, OptionalNumber};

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
        "a value of the op `addSheet` is not one its key takes"
    );
    assert_eq!(
        invalid_message(UnknownValue, &Echo::new("save_"), &Echo::new("save")),
        "a value of the op `save_` is not one its key takes; did you mean `save`?"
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
    assert_eq!(
        said(NoSheetAdded, "addSheet"),
        "the created workbook has no sheet yet; `addSheet` must add one before this op"
    );
    assert_eq!(
        said(StyleNameTaken, ""),
        "the style name is already declared by an earlier `style` op"
    );
    assert_eq!(
        said(NotColor, "#RRGGBB"),
        "the op has a color that is not written as #RRGGBB"
    );
}

#[test]
fn every_op_refusal_has_a_sentence_that_names_what_the_engine_found() {
    use OpRefusal::*;
    let said = |reason, hint: &str| refused_message(reason, &Echo::new(hint), OptionalNumber(None));
    assert_eq!(
        said(CorePropertiesExternal, "http://example.com/core.xml"),
        "the core properties relationship targets `http://example.com/core.xml`, outside the package, so the dates cannot be written"
    );
    assert_eq!(
        said(RelationshipsUnknown, "/_rels/.rels"),
        "the relationships of `/_rels/.rels` are not all known, so the core properties relationship cannot be added"
    );
    assert_eq!(
        said(PositionFromOne, ""),
        "positions count from 1, so 0 is not a position"
    );
    assert_eq!(
        refused_message(PositionOutOfRange, &Echo::new(""), OptionalNumber(Some(4))),
        "the position is past the end of the sheets; it must be 1 to 4"
    );
    assert_eq!(
        said(SheetMissing, ""),
        "the workbook has no sheet of that name, letter case aside"
    );
    assert_eq!(
        said(SheetNameInvalid, "too_long"),
        "the sheet name is not one Excel takes (too_long)"
    );
    assert_eq!(
        said(SheetNameTaken, "Data"),
        "the sheet name is the name of the sheet `Data`, letter case aside"
    );
    assert_eq!(
        said(LastSheet, ""),
        "the only sheet of the workbook cannot be deleted"
    );
    assert_eq!(
        said(LastVisibleSheet, ""),
        "the workbook would have no visible sheet left"
    );
    assert_eq!(
        said(SheetHidden, ""),
        "a hidden or very hidden sheet cannot be the active sheet"
    );
    assert_eq!(
        said(SheetIdExhausted, ""),
        "no sheetId is left for a new sheet"
    );
    assert_eq!(
        said(DefinedNameInvalid, "reference"),
        "the defined name is not one Excel takes (reference)"
    );
    assert_eq!(
        said(DefinedNameTable, "Sales"),
        "the defined name is the name of the table `Sales`, letter case aside"
    );
    assert_eq!(
        said(DefinedNameMissing, ""),
        "the workbook has no defined name of that name in that scope, letter case aside"
    );
    assert_eq!(
        said(DefinedNamesTooMany, ""),
        "the workbook cannot hold more than 65,536 defined names"
    );
    assert_eq!(said(FormulaMalformed, ""), "the formula cannot be read");
    assert_eq!(
        said(FormulaSheetMissing, "Gone"),
        "the formula names the sheet `Gone`, which the workbook does not have"
    );
}
