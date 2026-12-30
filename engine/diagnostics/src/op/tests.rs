//! Unit tests for the message of `op_invalid` and `op_refused` for each
//! reason.

use super::refused::{rows_message, rule_message};
use super::{invalid_message, refused_message};
use crate::Echo;
use crate::{OpReason, OpRefusal, OptionalNumber};

/// The message of `op_refused` for `reason` with a `hint` and none of the
/// numbers.
fn refused(reason: OpRefusal, hint: &str) -> String {
    let none = OptionalNumber(None);
    refused_message(reason, &Echo::new(hint), none, none, none, none, none)
}

fn none() -> OptionalNumber {
    OptionalNumber(None)
}

fn some(number: u64) -> OptionalNumber {
    OptionalNumber(Some(number))
}

#[test]
fn every_op_reason_has_a_sentence_that_uses_its_hint_where_it_has_one() {
    use OpReason::*;
    let said =
        |reason, hint: &str| invalid_message(reason, &Echo::new(""), &Echo::new(hint), none());
    assert_eq!(
        said(TooLarge, "1024"),
        "the line is longer than the 1024 bytes an op may take"
    );
    assert_eq!(
        invalid_message(
            ValuesTooMany,
            &Echo::new("rows"),
            &Echo::new("1024"),
            none()
        ),
        "the op `rows` holds more than the 1024 values an op may (for a `rows` op, the values in its `rows` and `columns` are not counted)"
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
        invalid_message(UnknownValue, &Echo::new("addSheet"), &Echo::new(""), none()),
        "a value of the op `addSheet` is not one its key takes"
    );
    assert_eq!(
        invalid_message(
            UnknownValue,
            &Echo::new("save_"),
            &Echo::new("save"),
            none()
        ),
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
        "`open` edits an input workbook, but none was given, or the path or the data given is empty"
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
    let said = refused;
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
        refused_message(
            PositionOutOfRange,
            &Echo::new(""),
            some(4),
            OptionalNumber(None),
            OptionalNumber(None),
            OptionalNumber(None),
            OptionalNumber(None)
        ),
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
    assert_eq!(
        said(FormulaThresholdOtherSheet, ""),
        "a point of a color scale, data bar or icon set has a formula that names a sheet, the rule's own sheet included; the engine does not write such a point: refer to a cell without naming its sheet"
    );
}

#[test]
fn the_op_reasons_of_rows_cells_ranges_and_styles_have_a_sentence() {
    use OpReason::*;
    let said =
        |reason, hint: &str| invalid_message(reason, &Echo::new(""), &Echo::new(hint), none());
    assert_eq!(
        said(StyleUndeclared, ""),
        "the op names a style that no earlier `style` op declared"
    );
    assert_eq!(said(TagsTooMany, ""), "a cell has more than one tag");
    assert_eq!(
        said(ValueTextInvalid, "YYYY-MM-DD"),
        "the op has a text that is not written as YYYY-MM-DD"
    );
    assert_eq!(
        said(InexactInteger, ""),
        "the op has an integer past 2^53 in absolute value, which a number cell cannot hold exactly"
    );
    assert_eq!(
        said(SingleCellRange, ""),
        "the range covers one cell, and a merged range covers more than one"
    );
    assert_eq!(
        said(NotCellReference, ""),
        "the op has a value that is not a cell reference such as `B3`"
    );
    assert_eq!(
        said(NotRange, ""),
        "the op has a value that is not a range of cells such as `A1:B2`"
    );
    assert_eq!(
        said(NotColumns, ""),
        "the op has a value that is not a column or a range of columns such as `B` or `B:D`"
    );
    assert_eq!(
        said(NotSalt, "16 bytes in base64"),
        "the op has a salt that is not 16 bytes in base64"
    );
    assert_eq!(
        said(FormulaLeadingEquals, ""),
        "the formula starts with '=', which a workbook does not store: write it without the '='"
    );
    assert_eq!(said(FormulaMalformed, ""), "the formula cannot be read");
    assert_eq!(
        said(FormulaPrefixUnknown, "ENCODEURL"),
        "the compat table does not say which prefix Excel writes for `ENCODEURL`, so the call cannot be written"
    );
    assert_eq!(
        said(FormulaSpaceBeforeParen, "SUM("),
        "Excel does not read a call written with whitespace between the name and '(' as a call: write `SUM(` with no whitespace"
    );
    assert_eq!(
        said(FormulaRequiredAfterOptional, "Y"),
        "the LAMBDA parameter `Y` is required but comes after an optional one: put the optional parameters ([x]) last"
    );
    assert_eq!(
        said(FormulaSpillOperator, "ANCHORARRAY"),
        "the spill range operator '#' is not converted: write `ANCHORARRAY(…)`"
    );
    assert_eq!(
        said(FormulaImplicitIntersection, "SINGLE"),
        "the implicit intersection operator '@' is not converted: write `SINGLE(…)`"
    );
    assert_eq!(
        invalid_message(FormulaTooLong, &Echo::new(""), &Echo::new(""), some(8192)),
        "the formula is longer than the 8192 UTF-16 code units Excel allows"
    );
    assert_eq!(
        said(ArrayNotAtCell, "A3"),
        "the range of an array formula must start at the cell the formula is written in, `A3`"
    );
}

#[test]
fn the_op_reasons_of_the_formulas_of_rules_have_a_sentence() {
    use OpReason::*;
    let said =
        |reason, hint: &str| invalid_message(reason, &Echo::new(""), &Echo::new(hint), none());
    assert_eq!(
        said(FormulaOtherWorkbook, ""),
        "a formula of a data validation or conditional format rule refers to another workbook or is a DDE link, which a rule cannot hold"
    );
    assert_eq!(
        said(FormulaThreeDReference, ""),
        "a formula of a rule holds a reference to a range of sheets (`Sheet1:Sheet3!A1`), which a rule cannot"
    );
    assert_eq!(
        said(FormulaStructuredReference, ""),
        "a formula of a rule holds a structured reference (`Table1[a]`), which a rule cannot: write the range"
    );
    assert_eq!(
        said(FormulaArrayConstant, ""),
        "a formula of a rule holds an array constant (`{1,2}`), which a rule cannot"
    );
    assert_eq!(
        said(FormulaUnionOperator, ""),
        "a formula of a rule holds the union operator ',' outside the arguments of a function, which a rule cannot"
    );
    assert_eq!(
        said(FormulaIntersectionOperator, ""),
        "a formula of a rule holds whitespace between two values, the intersection operator, which a rule cannot"
    );
    assert_eq!(
        said(FormulaLambdaParameter, ""),
        "a formula of a data validation rule names a LET or LAMBDA parameter, which a rule cannot when a formula of it names a sheet, the rule's own sheet included"
    );
    assert_eq!(
        said(FormulaRangeOperator, ""),
        "in a formula of a rule where a formula names a sheet, the rule's own sheet included, columns or rows are written with whitespace around their ':', or a ':' outside the arguments of a function does not join, with no whitespace around it, the two cells of one range or two columns or rows, or a ':' right before a sheet name follows a name or a cell that has no sheet name directly before it"
    );
    assert_eq!(
        said(FormulaListNotReference, "a defined name"),
        "the formula of a list that names a sheet, the rule's own sheet included, uses cells, so it must be one reference alone, such as `Lists!$A$1:$A$20`; give any other formula a defined name and write that name"
    );
    assert_eq!(
        said(FormulaOtherSheetRange, "a defined name"),
        "a formula of the rule is a range alone, which a rule cannot hold when a formula of it names a sheet, the rule's own sheet included: use one cell or a function of the range, or give the range a defined name and write that name"
    );
}

#[test]
fn the_op_reasons_of_data_validations_and_conditional_formats_have_a_sentence() {
    use OpReason::*;
    let said =
        |reason, hint: &str| invalid_message(reason, &Echo::new(""), &Echo::new(hint), none());
    assert_eq!(
        said(KeyNotForType, "top, bottom"),
        "the key does not go with the rest of the op: `top, bottom` is the values it is taken with, or the key it cannot be given with"
    );
    assert_eq!(said(PointsCount, "2 or 3"), "the rule takes 2 or 3 points");
    assert_eq!(said(MinAfterMax, ""), "`min` is greater than `max`");
    assert_eq!(
        said(ListValueComma, ""),
        "a value of the list holds a comma, which separates the values of a list"
    );
    assert_eq!(said(ListValueEmpty, ""), "a value of the list is empty");
    assert_eq!(
        invalid_message(ListTooLong, &Echo::new(""), &Echo::new(""), some(255)),
        "the values of the list, joined by commas, are longer than the 255 UTF-16 code units Excel allows"
    );
}

#[test]
fn the_op_refusals_of_rows_cells_ranges_and_styles_have_a_sentence() {
    use OpRefusal::*;
    let numbers = |reason, hint: &str, max, row, last_row, last_column| {
        let none = OptionalNumber(None);
        refused_message(
            reason,
            &Echo::new(hint),
            max,
            row,
            last_row,
            last_column,
            none,
        )
    };
    let none = OptionalNumber(None);
    assert_eq!(
        refused(RowsOnExistingSheet, ""),
        "`rows` writes only to a sheet that the session added, and this sheet is in the workbook"
    );
    assert_eq!(
        numbers(CellBehindRows, "", none, none, some(5), none),
        "the cell is not after the rows written; the last row written is row 5"
    );
    assert_eq!(
        numbers(CellBehindRows, "", none, none, some(5), some(3)),
        "the cell is not after the last cell written, which is in column 3 of row 5"
    );
    assert_eq!(
        numbers(RowOutOfOrder, "", none, some(2), some(5), none),
        "row 2 is not after row 5, the last row written or, for the first row of `appendRows`, the last row of the sheet"
    );
    assert_eq!(
        refused(DateOutOfRange, ""),
        "the date, time or elapsed time has no serial date-time in the date system of the workbook"
    );
    assert_eq!(
        refused(MergeOverlap, "A1:B2"),
        "the range overlaps the range `A1:B2`, which is merged before it"
    );
    assert_eq!(
        numbers(MergesTooMany, "", some(262_144), none, none, none),
        "the sheets of the session would hold more than 262144 merged ranges in all"
    );
    assert_eq!(
        numbers(SheetsWithRowsTooMany, "", some(8), none, none, none),
        "the session already writes rows to 8 sheets, the most it may, and this op would write rows to another"
    );
    assert_eq!(
        numbers(ColumnWidthsTooMany, "", some(65_536), none, none, none),
        "the sheets of the session would hold more than 65536 column width ranges in all"
    );
    assert_eq!(
        refused(ClearOnAddedSheet, ""),
        "`clearValues` clears values the workbook has, and a sheet the session added has none"
    );
    assert_eq!(
        refused(WidthResetOnAddedSheet, ""),
        "`width: null` resets a width the workbook has, and a sheet the session added has none"
    );
    assert_eq!(
        refused(FormatReplaceOnAddedSheet, ""),
        "`replaceFormat` replaces a cell format the workbook has, and a sheet the session added has none"
    );
    assert_eq!(
        refused(StylesMissingStrict, ""),
        "the Strict workbook has no styles part, and a Transitional one cannot be added to it"
    );
    assert_eq!(
        numbers(StyleItemsTooMany, "fonts", some(512), none, none, none),
        "the styles part would hold more than 512 fonts"
    );
}

#[test]
fn the_op_refusals_of_the_rows_of_existing_sheets_have_a_sentence() {
    use OpRefusal::*;
    let none = OptionalNumber(None);
    assert_eq!(
        refused(RowsOnAddedSheet, "rows"),
        "`appendRows` and `replaceRows` write to the rows of a sheet the workbook had; the rows of a sheet the session added are written with `rows`"
    );
    assert_eq!(
        refused_message(
            RowInAppendedRows,
            &Echo::new(""),
            none,
            some(12),
            none,
            none,
            some(10)
        ),
        "row 12 is not above row 10, the first row `appendRows` wrote, so the op cannot change it"
    );
    assert_eq!(
        refused(RowsReplaced, ""),
        "`replaceRows` replaced the rows of the sheet, so the op cannot change its rows or add rows to it"
    );
    assert_eq!(
        refused(RowsEdited, ""),
        "an earlier op changed the rows of the sheet, so `replaceRows` cannot replace them"
    );
    assert_eq!(
        refused(TableHeader, "A1:C5"),
        "the op would write to the header rows of the table `A1:C5`, and Excel repairs a table whose header cell is not the name of its column"
    );
}

#[test]
fn the_op_refusals_of_the_layout_of_existing_sheets_have_a_sentence() {
    use OpRefusal::*;
    let none = OptionalNumber(None);
    assert_eq!(
        refused(MergeTable, "J10:K12"),
        "the range overlaps the table `J10:K12`, and cells of a table cannot be merged"
    );
    assert_eq!(
        refused(MergeMissing, ""),
        "the sheet has no merged range with these corners, so there is nothing to unmerge"
    );
    assert_eq!(
        refused(NotWorksheet, ""),
        "the sheet is not a worksheet, and the op is for the cells and layout of a worksheet"
    );
    assert_eq!(
        refused_message(
            RowHeightsTooMany,
            &Echo::new(""),
            some(65_536),
            none,
            none,
            none,
            none
        ),
        "the sheets of the session would hold more than 65536 rows with a height in all"
    );
    assert_eq!(
        refused(UnmergeOnAddedSheet, ""),
        "`unmerge` removes a merged range the workbook has, and a sheet the session added has none"
    );
    assert_eq!(
        refused(RowHeightOnAddedSheet, "height"),
        "`rowHeight` sets the height of a row of a sheet the workbook has; a row of a sheet the session added takes its height from the `height` of the row in `rows`"
    );
    assert_eq!(
        refused(UnprotectOnAddedSheet, ""),
        "`unprotectSheet` removes a protection the workbook has, and a sheet the session added has none"
    );
    assert_eq!(
        refused(MetadataUnreadable, "/xl/metadata.xml"),
        "the metadata part `/xl/metadata.xml` of the workbook cannot be read, so a dynamic array formula cannot be added to it"
    );
    assert_eq!(
        refused(CellInFormula, "E1:E10"),
        "the cell is in the range `E1:E10` of a formula, which owns the value of its cells, so the op cannot write a value to it"
    );
}

#[test]
fn the_op_refusals_of_data_validations_and_conditional_formats_have_a_sentence() {
    use OpRefusal::*;
    let with_max = |reason, max| {
        let none = OptionalNumber(None);
        refused_message(reason, &Echo::new(""), some(max), none, none, none, none)
    };
    assert_eq!(
        refused(StyleNotDifferential, "font.size"),
        "the style has `font.size`, which a conditional format cannot hold"
    );
    assert_eq!(
        with_max(DataValidationsTooMany, 65_534),
        "the sheets of the session, or a list of one sheet, would hold more than 65534 data validations"
    );
    assert_eq!(
        refused(DataValidationOverlap, "A1:C10"),
        "the range shares a cell with the range `A1:C10` of a data validation, and a cell can have only one"
    );
    assert_eq!(
        with_max(RuleRangesTooMany, 262_144),
        "the rules of a list of the sheet would have, or already have, more than 262144 cell ranges"
    );
    assert_eq!(
        with_max(FormulaTooLong, 8192),
        "a formula of the rule is longer than the 8192 UTF-16 code units Excel allows once the sheets it names are renamed or deleted by later ops"
    );
    assert_eq!(
        with_max(ConditionalFormatsTooMany, 65_536),
        "the sheets of the session would hold more than 65536 conditional format rules in all"
    );
    assert_eq!(
        refused(RulePartlyInRange, "A1:C10"),
        "the range covers the range `A1:C10` of a rule in part, and an op removes only the rules whose range it covers whole"
    );
    assert_eq!(
        refused(RemoveDataValidationOnAddedSheet, ""),
        "`removeDataValidation` removes a data validation the workbook has, and a sheet the session added has none"
    );
    assert_eq!(
        refused(RemoveConditionalFormatOnAddedSheet, ""),
        "`removeConditionalFormat` removes a conditional format the workbook has, and a sheet the session added has none"
    );
    assert_eq!(
        refused(DataValidationMissing, ""),
        "the sheet has no data validation whose range is inside the range, so there is nothing to remove"
    );
    assert_eq!(
        refused(ConditionalFormatMissing, ""),
        "the sheet has no conditional format rule whose range is inside the range, so there is nothing to remove"
    );
}

#[test]
fn a_refusal_that_is_not_of_the_rule_ops_has_an_empty_rule_message() {
    let hint = Echo::new("");
    assert_eq!(rule_message(OpRefusal::MergeMissing, &hint, none()), "");
}

#[test]
fn every_op_refusal_has_a_message_that_is_not_empty() {
    for reason in OpRefusal::ALL {
        assert_ne!(refused(*reason, "x"), "", "{reason:?}");
    }
}

#[test]
fn every_op_reason_has_a_message_that_is_not_empty() {
    for reason in OpReason::ALL {
        let said = invalid_message(*reason, &Echo::new("x"), &Echo::new("x"), none());
        assert_ne!(said, "", "{reason:?}");
    }
}

#[test]
fn a_refusal_that_is_not_of_the_row_ops_has_an_empty_rows_message() {
    let hint = Echo::new("");
    assert_eq!(
        rows_message(OpRefusal::MergeMissing, &hint, none(), none()),
        ""
    );
}
