//! The message of `op_refused`.

use crate::{Echo, OpRefusal, OptionalNumber};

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
        OpRefusal::FormulaMalformed => String::from("the formula cannot be read"),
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
        OpRefusal::RowsOnAddedSheet
        | OpRefusal::RowInAppendedRows
        | OpRefusal::RowsReplaced
        | OpRefusal::RowsEdited => rows_message(reason, hint, row, first_row),
        OpRefusal::TableHeader => format!(
            "the op would write to the header rows of the table `{hint}`, and Excel repairs a table whose header cell is not the name of its column"
        ),
        OpRefusal::CellInFormula => format!(
            "the cell is in the range `{hint}` of a formula, which owns the value of its cells, so the op cannot write a value to it"
        ),
        OpRefusal::FormulaThresholdOtherSheet
        | OpRefusal::StyleNotDifferential
        | OpRefusal::DataValidationsTooMany
        | OpRefusal::ConditionalFormatsTooMany
        | OpRefusal::RulePartlyInRange
        | OpRefusal::RemoveDataValidationOnAddedSheet
        | OpRefusal::RemoveConditionalFormatOnAddedSheet
        | OpRefusal::DataValidationMissing
        | OpRefusal::ConditionalFormatMissing
        | OpRefusal::DataValidationOverlap
        | OpRefusal::RuleRangesTooMany
        | OpRefusal::FormulaTooLong => rule_message(reason, hint, max),
    }
}

/// The message of the refusals of `appendRows`, `replaceRows` and the ops that
/// follow them; empty for another reason (`refused_message` calls it with these
/// four reasons only).
pub(super) fn rows_message(
    reason: OpRefusal,
    hint: &Echo,
    row: OptionalNumber,
    first_row: OptionalNumber,
) -> String {
    match reason {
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
        _ => String::new(),
    }
}

/// The message of the refusals of the data validation and conditional format
/// ops; empty for another reason (`refused_message` calls it with these twelve
/// reasons only).
pub(super) fn rule_message(reason: OpRefusal, hint: &Echo, max: OptionalNumber) -> String {
    match reason {
        OpRefusal::FormulaThresholdOtherSheet => String::from(
            "a point of a color scale, data bar or icon set has a formula that names a sheet, the rule's own sheet included; the engine does not write such a point: refer to a cell without naming its sheet",
        ),
        OpRefusal::StyleNotDifferential => {
            format!("the style has `{hint}`, which a conditional format cannot hold")
        }
        OpRefusal::DataValidationsTooMany => format!(
            "the sheets of the session, or a list of one sheet, would hold more than {max} data validations"
        ),
        OpRefusal::DataValidationOverlap => format!(
            "the range shares a cell with the range `{hint}` of a data validation, and a cell can have only one"
        ),
        OpRefusal::RuleRangesTooMany => format!(
            "the rules of a list of the sheet would have, or already have, more than {max} cell ranges"
        ),
        OpRefusal::ConditionalFormatsTooMany => format!(
            "the sheets of the session would hold more than {max} conditional format rules in all"
        ),
        OpRefusal::RulePartlyInRange => format!(
            "the range covers the range `{hint}` of a rule in part, and an op removes only the rules whose range it covers whole"
        ),
        OpRefusal::RemoveDataValidationOnAddedSheet => String::from(
            "`removeDataValidation` removes a data validation the workbook has, and a sheet the session added has none",
        ),
        OpRefusal::RemoveConditionalFormatOnAddedSheet => String::from(
            "`removeConditionalFormat` removes a conditional format the workbook has, and a sheet the session added has none",
        ),
        OpRefusal::DataValidationMissing => String::from(
            "the sheet has no data validation whose range is inside the range, so there is nothing to remove",
        ),
        OpRefusal::ConditionalFormatMissing => String::from(
            "the sheet has no conditional format rule whose range is inside the range, so there is nothing to remove",
        ),
        OpRefusal::FormulaTooLong => format!(
            "a formula of the rule is longer than the {max} UTF-16 code units Excel allows once the sheets it names are renamed or deleted by later ops"
        ),
        _ => String::new(),
    }
}
