//! Unit tests for the message of `op_invalid` and `op_refused` for each
//! reason.

use super::{invalid_message, refused_message};
use crate::Echo;
use crate::{OpReason, OpRefusal, OptionalNumber, RowArgs};

/// The message of `op_refused` for `reason` with a `hint`, none of the numbers
/// and an op that no message tells from another.
fn refused(reason: OpRefusal, hint: &str) -> String {
    refused_of("cell", reason, hint)
}

/// As [`refused`], for the op `op`.
fn refused_of(op: &str, reason: OpRefusal, hint: &str) -> String {
    let none = OptionalNumber(None);
    refused_message(
        reason,
        &Echo::new(op),
        &Echo::new(hint),
        none,
        RowArgs::default(),
    )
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
        "the relationships of `/_rels/.rels` are not all known, so they cannot be changed"
    );
    assert_eq!(
        said(PositionFromOne, ""),
        "positions count from 1, so 0 is not a position"
    );
    assert_eq!(
        refused_message(
            PositionOutOfRange,
            &Echo::new("cell"),
            &Echo::new(""),
            some(4),
            RowArgs::default()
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
    assert_eq!(
        said(FormulaLeadingEquals, ""),
        "the formula starts with '=', which a workbook does not store: write it without the '='"
    );
    assert_eq!(
        said(FormulaMalformed, ""),
        "the formula is empty or only white space, or cannot be read"
    );
    assert_eq!(
        said(FormulaSheetMissing, "Gone"),
        "the formula names the sheet `Gone`, which the workbook does not have"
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
        "the range covers one cell, and the op takes a range of more than one"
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
    assert_eq!(
        said(FormulaMalformed, ""),
        "the formula is empty or only white space, or cannot be read"
    );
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
    assert_eq!(
        said(ColumnNameTaken, "Item"),
        "the column name is that of an earlier column, `Item`, letter case aside"
    );
    assert_eq!(
        said(DestinationsTooMany, "url, target or definedName"),
        "the link has more than one destination; give one of url, target or definedName"
    );
    assert_eq!(
        said(UrlInvalid, "at most one #"),
        "the URL is not one a link can hold; it must have at most one #"
    );
}

#[test]
fn the_op_refusals_of_rows_cells_ranges_and_styles_have_a_sentence() {
    use OpRefusal::*;
    let numbers = |reason, hint: &str, max, row, last_row, last_column| {
        let rows = RowArgs {
            row,
            last_row,
            last_column,
            ..RowArgs::default()
        };
        refused_message(reason, &Echo::new("cell"), &Echo::new(hint), max, rows)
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
            &Echo::new("cell"),
            &Echo::new(""),
            none,
            RowArgs {
                row: some(12),
                first_row: some(10),
                ..RowArgs::default()
            }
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
    assert_eq!(
        refused(AutoFilterTable, "A1:C5"),
        "the range of the op overlaps `A1:C5`, and the filter of a sheet and a table share no cell"
    );
}

#[test]
fn the_op_refusals_of_the_tables_added_have_a_sentence() {
    use OpRefusal::*;
    let most = |reason, max| {
        let hint = Echo::new("");
        refused_message(
            reason,
            &Echo::new("addTable"),
            &hint,
            some(max),
            RowArgs::default(),
        )
    };
    for (found, expected) in [
        (
            refused(TableArray, "A1:C5"),
            "the rows hold an array formula, or a formula that spills, in a column of the table `A1:C5`, and a table holds none",
        ),
        (
            refused(TableNameInvalid, "character"),
            "the table name is not one Excel takes (character)",
        ),
        (
            refused(TableNameTaken, "Sales"),
            "the table name is the name of the table or the defined name `Sales`, letter case aside",
        ),
        (
            refused(TableOverlap, "A1:C5"),
            "the table overlaps the table `A1:C5`, and two tables share no cell",
        ),
        (
            refused(TableMerge, "A1:B1"),
            "the table overlaps the merged range `A1:B1`, and cells of a table cannot be merged",
        ),
        (
            most(TablesTooMany, 1024),
            "the session would add more than 1024 tables in all",
        ),
        (
            most(TableColumnsTooMany, 16384),
            "the tables the session adds would have more than 16384 columns in all",
        ),
    ] {
        assert_eq!(found, expected);
    }
}

#[test]
fn the_op_refusals_of_links_and_notes_have_a_sentence() {
    use OpRefusal::*;
    let most = |reason, max| {
        let (op, hint) = (Echo::new("hyperlink"), Echo::new(""));
        refused_message(reason, &op, &hint, some(max), RowArgs::default())
    };
    for (found, expected) in [
        (
            refused(HyperlinkOverlap, "A1:B2"),
            "the range shares a cell with the link of `A1:B2`",
        ),
        (
            refused(HyperlinkSheetDeleted, ""),
            "a later op deleted the sheet the link goes to",
        ),
        (
            most(HyperlinksTooMany, 65_530),
            "the sheet or the session would have more than 65530 links",
        ),
        (refused(NoteThreaded, ""), "the cell has a threaded comment"),
        (
            refused(NoteInStrict, ""),
            "a Strict workbook cannot hold a note",
        ),
        (
            refused(NotesUnsupported, "/xl/comments1.xml"),
            "a note cannot be added to `/xl/comments1.xml`",
        ),
        (
            most(NotesTooMany, 65_536),
            "the session would add more than 65536 notes",
        ),
        (
            most(HeldTextTooLarge, 15_728_640),
            "the links and notes of the session would take more than 15728640 bytes",
        ),
    ] {
        assert_eq!(found, expected);
    }
}

#[test]
fn the_refusals_of_replacerows_about_a_table_say_what_the_rows_do_to_it() {
    use OpRefusal::*;
    for (reason, hint, expected) in [
        (
            TableHeader,
            "A1:C5",
            "`replaceRows` cannot keep the table `A1:C5`: it takes rows only for the one table of a sheet, with one header row, no totals row and the cells of the sheet as its data, and the row of its header must hold the name of each of its columns once; the reference page `write-ops-tables` gives every condition",
        ),
        (
            AutoFilterTable,
            "C3:F9",
            "the range the table would have overlaps the filter `C3:F9` of the sheet, and the filter of a sheet and a table share no cell",
        ),
        (
            TableMerge,
            "C3:D3",
            "the range the table would have overlaps the merged range `C3:D3`, and cells of a table cannot be merged",
        ),
    ] {
        assert_eq!(refused_of("replaceRows", reason, hint), expected);
    }
}

#[test]
fn the_op_refusals_of_the_layout_of_existing_sheets_have_a_sentence() {
    use OpRefusal::*;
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
            &Echo::new("cell"),
            &Echo::new(""),
            some(65_536),
            RowArgs::default()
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
