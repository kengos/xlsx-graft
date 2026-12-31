//! The messages of `op_invalid` and `op_refused`. The reasons are in
//! `reason/op.rs` and `reason/op/refusal.rs`.

use crate::{Echo, OpReason, OpRefusal, OptionalNumber};

/// The message of `op_invalid` for `reason`, with `hint` as the reason
/// defines it and `op` the name the line writes for its op. Where the op is,
/// is the diagnostic's location.
pub(crate) fn invalid_message(
    reason: OpReason,
    op: &Echo,
    hint: &Echo,
    max: OptionalNumber,
) -> String {
    match reason {
        OpReason::TooLarge => format!("the line is longer than the {hint} bytes an op may take"),
        OpReason::ValuesTooMany => {
            format!(
                "the op `{op}` holds more than the {hint} values an op may (for a `rows` op, the values in its `rows` and `columns` are not counted)"
            )
        }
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
            format!("a value of the op `{op}` is not one its key takes")
        }
        OpReason::UnknownValue => {
            format!("a value of the op `{op}` is not one its key takes; did you mean `{hint}`?")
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
        OpReason::InputMissing => String::from(
            "`open` edits an input workbook, but none was given, or the path or the data given is \
             empty",
        ),
        OpReason::CreatedOnOpen => String::from(
            "`properties.created` is set on an opened workbook, whose created date is kept",
        ),
        OpReason::NoSheetAdded => {
            format!("the created workbook has no sheet yet; `{hint}` must add one before this op")
        }
        OpReason::StyleNameTaken => {
            String::from("the style name is already declared by an earlier `style` op")
        }
        OpReason::NotColor => format!("the op has a color that is not written as {hint}"),
        OpReason::StyleUndeclared => {
            String::from("the op names a style that no earlier `style` op declared")
        }
        OpReason::TagsTooMany => String::from("a cell has more than one tag"),
        OpReason::ValueTextInvalid => format!("the op has a text that is not written as {hint}"),
        OpReason::InexactInteger => String::from(
            "the op has an integer past 2^53 in absolute value, which a number cell cannot hold exactly",
        ),
        OpReason::SingleCellRange => {
            String::from("the range covers one cell, and the op takes a range of more than one")
        }
        OpReason::NotCellReference => {
            String::from("the op has a value that is not a cell reference such as `B3`")
        }
        OpReason::NotRange => {
            String::from("the op has a value that is not a range of cells such as `A1:B2`")
        }
        OpReason::NotColumns => String::from(
            "the op has a value that is not a column or a range of columns such as `B` or `B:D`",
        ),
        OpReason::NotSalt => format!("the op has a salt that is not {hint}"),
        OpReason::FormulaLeadingEquals => String::from(
            "the formula starts with '=', which a workbook does not store: write it without the '='",
        ),
        OpReason::FormulaMalformed => {
            String::from("the formula is empty or only white space, or cannot be read")
        }
        OpReason::FormulaPrefixUnknown => format!(
            "the compat table does not say which prefix Excel writes for `{hint}`, so the call cannot be written"
        ),
        OpReason::FormulaSpaceBeforeParen => format!(
            "Excel does not read a call written with whitespace between the name and '(' as a call: write `{hint}` with no whitespace"
        ),
        OpReason::FormulaRequiredAfterOptional => format!(
            "the LAMBDA parameter `{hint}` is required but comes after an optional one: put the optional parameters ([x]) last"
        ),
        OpReason::FormulaSpillOperator => {
            format!("the spill range operator '#' is not converted: write `{hint}(…)`")
        }
        OpReason::FormulaImplicitIntersection => {
            format!("the implicit intersection operator '@' is not converted: write `{hint}(…)`")
        }
        OpReason::FormulaTooLong => {
            format!("the formula is longer than the {max} UTF-16 code units Excel allows")
        }
        OpReason::ArrayNotAtCell => format!(
            "the range of an array formula must start at the cell the formula is written in, `{hint}`"
        ),
    }
}

/// The message of `op_refused` for `reason`, with `hint` as the reason defines
/// it, `max` the largest value the op may give, `row` the row the op gave,
/// `last_row` the last row written (for the first row of `appendRows`, the last
/// row of the sheet), `last_column` the column of the last cell written in the
/// last row written and `first_row` the first row `appendRows` wrote, each when
/// the reason has one.
pub(crate) fn refused_message(
    reason: OpRefusal,
    hint: &Echo,
    max: OptionalNumber,
    row: OptionalNumber,
    last_row: OptionalNumber,
    last_column: OptionalNumber,
    first_row: OptionalNumber,
) -> String {
    match reason {
        OpRefusal::CorePropertiesExternal => format!(
            "the core properties relationship targets `{hint}`, outside the package, so the dates cannot be written"
        ),
        OpRefusal::RelationshipsUnknown => format!(
            "the relationships of `{hint}` are not all known, so the core properties relationship cannot be added"
        ),
        OpRefusal::PositionFromOne => {
            String::from("positions count from 1, so 0 is not a position")
        }
        OpRefusal::PositionOutOfRange => {
            format!("the position is past the end of the sheets; it must be 1 to {max}")
        }
        OpRefusal::SheetMissing => {
            String::from("the workbook has no sheet of that name, letter case aside")
        }
        OpRefusal::SheetNameInvalid => {
            format!("the sheet name is not one Excel takes ({hint})")
        }
        OpRefusal::SheetNameTaken => {
            format!("the sheet name is the name of the sheet `{hint}`, letter case aside")
        }
        OpRefusal::LastSheet => String::from("the only sheet of the workbook cannot be deleted"),
        OpRefusal::LastVisibleSheet => {
            String::from("the workbook would have no visible sheet left")
        }
        OpRefusal::SheetHidden => {
            String::from("a hidden or very hidden sheet cannot be the active sheet")
        }
        OpRefusal::SheetIdExhausted => String::from("no sheetId is left for a new sheet"),
        OpRefusal::DefinedNameInvalid => {
            format!("the defined name is not one Excel takes ({hint})")
        }
        OpRefusal::DefinedNameTable => {
            format!("the defined name is the name of the table `{hint}`, letter case aside")
        }
        OpRefusal::DefinedNameMissing => String::from(
            "the workbook has no defined name of that name in that scope, letter case aside",
        ),
        OpRefusal::DefinedNamesTooMany => {
            String::from("the workbook cannot hold more than 65,536 defined names")
        }
        OpRefusal::FormulaLeadingEquals => String::from(
            "the formula starts with '=', which a workbook does not store: write it without the '='",
        ),
        OpRefusal::FormulaMalformed => {
            String::from("the formula is empty or only white space, or cannot be read")
        }
        OpRefusal::FormulaSheetMissing => {
            format!("the formula names the sheet `{hint}`, which the workbook does not have")
        }
        OpRefusal::RowsOnExistingSheet => String::from(
            "`rows` writes only to a sheet that the session added, and this sheet is in the workbook",
        ),
        OpRefusal::CellBehindRows if last_column.0.is_some() => format!(
            "the cell is not after the last cell written, which is in column {last_column} of row {last_row}"
        ),
        OpRefusal::CellBehindRows => {
            format!(
                "the cell is not after the rows written; the last row written is row {last_row}"
            )
        }
        OpRefusal::RowOutOfOrder => {
            format!(
                "row {row} is not after row {last_row}, the last row written or, for the first row of `appendRows`, the last row of the sheet"
            )
        }
        OpRefusal::DateOutOfRange => String::from(
            "the date, time or elapsed time has no serial date-time in the date system of the workbook",
        ),
        OpRefusal::MergeOverlap => {
            format!("the range overlaps the range `{hint}`, which is merged before it")
        }
        OpRefusal::MergesTooMany => {
            format!("the sheets of the session would hold more than {max} merged ranges in all")
        }
        OpRefusal::SheetsWithRowsTooMany => format!(
            "the session already writes rows to {max} sheets, the most it may, and this op would write rows to another"
        ),
        OpRefusal::ColumnWidthsTooMany => {
            format!(
                "the sheets of the session would hold more than {max} column width ranges in all"
            )
        }
        OpRefusal::ClearOnAddedSheet => String::from(
            "`clearValues` clears values the workbook has, and a sheet the session added has none",
        ),
        OpRefusal::WidthResetOnAddedSheet => String::from(
            "`width: null` resets a width the workbook has, and a sheet the session added has none",
        ),
        OpRefusal::FormatReplaceOnAddedSheet => String::from(
            "`replaceFormat` replaces a cell format the workbook has, and a sheet the session added has none",
        ),
        OpRefusal::StylesMissingStrict => String::from(
            "the Strict workbook has no styles part, and a Transitional one cannot be added to it",
        ),
        OpRefusal::StyleItemsTooMany => {
            format!("the styles part would hold more than {max} {hint}")
        }
        OpRefusal::MergeTable => {
            format!("the range overlaps the table `{hint}`, and cells of a table cannot be merged")
        }
        OpRefusal::MergeMissing => String::from(
            "the sheet has no merged range with these corners, so there is nothing to unmerge",
        ),
        OpRefusal::NotWorksheet => String::from(
            "the sheet is not a worksheet, and the op is for the cells and layout of a worksheet",
        ),
        OpRefusal::RowHeightsTooMany => {
            format!(
                "the sheets of the session would hold more than {max} rows with a height in all"
            )
        }
        OpRefusal::UnmergeOnAddedSheet => String::from(
            "`unmerge` removes a merged range the workbook has, and a sheet the session added has none",
        ),
        OpRefusal::RowHeightOnAddedSheet => format!(
            "`rowHeight` sets the height of a row of a sheet the workbook has; a row of a sheet the session added takes its height from the `{hint}` of the row in `rows`"
        ),
        OpRefusal::UnprotectOnAddedSheet => String::from(
            "`unprotectSheet` removes a protection the workbook has, and a sheet the session added has none",
        ),
        OpRefusal::MetadataUnreadable => format!(
            "the metadata part `{hint}` of the workbook cannot be read, so a dynamic array formula cannot be added to it"
        ),
        OpRefusal::RowsOnAddedSheet => format!(
            "`appendRows` and `replaceRows` write to the rows of a sheet the workbook had; the rows of a sheet the session added are written with `{hint}`"
        ),
        OpRefusal::RowInAppendedRows => format!(
            "row {row} is not above row {first_row}, the first row `appendRows` wrote, so the op cannot change it"
        ),
        OpRefusal::RowsReplaced => String::from(
            "`replaceRows` replaced the rows of the sheet, so the op cannot change its rows or add rows to it",
        ),
        OpRefusal::RowsEdited => String::from(
            "an earlier op changed the rows of the sheet, so `replaceRows` cannot replace them",
        ),
        OpRefusal::TableHeader => format!(
            "the op would write to the header rows of the table `{hint}`, and Excel repairs a table whose header cell is not the name of its column"
        ),
        OpRefusal::AutoFilterTable => format!(
            "the range overlaps the table `{hint}`, and the filter of a sheet and a table share no cell"
        ),
        OpRefusal::CellInFormula => format!(
            "the cell is in the range `{hint}` of a formula, which owns the value of its cells, so the op cannot write a value to it"
        ),
    }
}

#[cfg(test)]
mod tests;
