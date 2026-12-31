//! The message of `op_refused`, one for each reason of `reason/op/refusal.rs`.
//! Those about a table are in `refused/table.rs`.

mod table;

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
            "the relationships of `{hint}` are not all known, so a relationship cannot be added to them"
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
        OpRefusal::DefinedNameTable => table::defined_name(hint),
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
        OpRefusal::MergeTable => table::merged(hint),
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
        OpRefusal::TableHeader => table::header(hint),
        OpRefusal::TableArray => table::array(hint),
        OpRefusal::AutoFilterTable => table::auto_filter(hint),
        OpRefusal::TableNameInvalid => table::name_invalid(hint),
        OpRefusal::TableNameTaken => table::name_taken(hint),
        OpRefusal::TableOverlap => table::overlap(hint),
        OpRefusal::TableMerge => table::merge(hint),
        OpRefusal::TablesTooMany => table::too_many(max),
        OpRefusal::TableColumnsTooMany => table::columns_too_many(max),
        OpRefusal::CellInFormula => format!(
            "the cell is in the range `{hint}` of a formula, which owns the value of its cells, so the op cannot write a value to it"
        ),
    }
}
