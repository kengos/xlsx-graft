//! The reasons of `op_invalid` and `op_refused`, the diagnostics about the
//! ops of a write session.

use super::{ArgValue, Serialize, Serializer, fmt};

reasons! {
    /// Why an op of a write session is not valid: what `op_invalid` reports.
    /// `hint` of the diagnostic is what each reason defines: the key or op
    /// name to write, or the type, the range, the date form, the byte limit,
    /// or where the JSON parser stopped; the caller's wrong spelling is in
    /// the `location`'s `pointer`, not in the `hint`.
    OpReason {
        /// A line is longer than the most bytes an op may take; `hint` is
        /// that number. The session stops at it.
        TooLarge => "too_large",
        /// A line holds more JSON values than an op may: more than 1,024
        /// (every object, array, string, number, boolean and `null`; the keys
        /// and the object that is the line itself are not counted), or, for a
        /// `rows` op, more than that outside its `rows` and `columns`; `hint`
        /// is that number. The session stops at it.
        ValuesTooMany => "values_too_many",
        /// A line is not JSON; `hint` is where the parser stopped in the line,
        /// as `column 7`.
        Malformed => "malformed",
        /// A line is JSON but not an object.
        NotObject => "not_object",
        /// An object lacks a key it needs; `hint` is the key.
        Required => "required",
        /// An object has a key it does not take; `hint` is the key it is
        /// likely meant to be, or empty.
        UnknownKey => "unknown_key",
        /// A value is not of the type its key takes; `hint` says the type.
        WrongType => "wrong_type",
        /// A value is outside the range its key takes; `hint` says the range.
        OutOfRange => "out_of_range",
        /// A date is not written as `YYYY-MM-DDThh:mm:ssZ`, or is no date of
        /// the calendar; `hint` is the form.
        NotDate => "not_date",
        /// The value of a key that takes one of a set of values (`op`
        /// included) is not one of them; `hint` is the value it is likely
        /// meant to be, when the value is that one written in snake_case,
        /// or empty.
        UnknownValue => "unknown_value",
        /// The first op is not `create` or `open`, or there is no op; `hint`
        /// is the op it is likely meant to be, when its name is `create` or
        /// `open` written in snake_case (such as `open_`), or empty.
        MissingOpen => "missing_open",
        /// A `create` or `open` is not the first op.
        OpenNotFirst => "open_not_first",
        /// The ops end without a `save`.
        MissingSave => "missing_save",
        /// An op follows the `save`.
        LineAfterSave => "line_after_save",
        /// `create` was given an input workbook.
        InputGiven => "input_given",
        /// `open` was given no input workbook.
        InputMissing => "input_missing",
        /// `properties.created` was given for an opened workbook, whose
        /// created date is kept.
        CreatedOnOpen => "created_on_open",
        /// In a created workbook, a `renameSheet`, `deleteSheet`, `moveSheet`,
        /// `setSheetState`, `activateSheet`, `setDefinedName` or
        /// `removeDefinedName` op, or `save`, comes before the first
        /// `addSheet` (which replaces the built-in sheet). `style` is allowed
        /// there, and an op name the engine does not know is `unknown_value`;
        /// `hint` is `addSheet`.
        NoSheetAdded => "no_sheet_added",
        /// A `style` op gives a name an earlier `style` op declared.
        StyleNameTaken => "style_name_taken",
        /// A color is not written as `#RRGGBB`; `hint` is that form.
        NotColor => "not_color",
        /// A `style` name of a cell, a column or a `cell` op is not one an
        /// earlier `style` op declared.
        StyleUndeclared => "style_undeclared",
        /// A tagged cell has more than one tag besides its `style`.
        TagsTooMany => "tags_too_many",
        /// A text is not the date, time, date-time, elapsed time or error
        /// value its type or tag stands for; `hint` is how the type writes
        /// it, such as `YYYY-MM-DD`.
        ValueTextInvalid => "value_text_invalid",
        /// An integer of a cell whose absolute value is past 2^53, which a
        /// number cell cannot hold exactly.
        InexactInteger => "inexact_integer",
        /// A range to merge covers one cell, and a merged range covers more
        /// than one.
        SingleCellRange => "single_cell_range",
        /// The `at` of a `cell` op is not a cell reference such as `B3`.
        NotCellReference => "not_cell_reference",
        /// The `range` of a `merge` op is not a range of cells such as
        /// `A1:B2`.
        NotRange => "not_range",
        /// The `columns` of a `columnWidth` op is not a column or a range of
        /// columns such as `B` or `B:D`.
        NotColumns => "not_columns",
        /// The `salt` of a `protectSheet` op is not the base64 of 16 bytes;
        /// `hint` is `16 bytes in base64`.
        NotSalt => "not_salt",
        /// The formula of a cell starts with `=`, which a workbook does not
        /// store.
        FormulaLeadingEquals => "formula_leading_equals",
        /// The formula of a cell cannot be read whole.
        FormulaMalformed => "formula_malformed",
        /// The formula of a cell calls a function whose prefix the compat
        /// table does not say; `hint` is the function's name.
        FormulaPrefixUnknown => "formula_prefix_unknown",
        /// The formula of a cell has whitespace between a function's name and
        /// its `(`; `hint` is the name and `(`, such as `SUM(`.
        FormulaSpaceBeforeParen => "formula_space_before_paren",
        /// A LAMBDA of the formula of a cell has a required parameter after
        /// one that may be left out; `hint` is the first such parameter.
        FormulaRequiredAfterOptional => "formula_required_after_optional",
        /// The formula of a cell holds the spill range operator `#`; `hint`
        /// is the function to write instead, `ANCHORARRAY`.
        FormulaSpillOperator => "formula_spill_operator",
        /// The formula of a cell holds the implicit intersection operator
        /// `@`; `hint` is the function to write instead, `SINGLE`.
        FormulaImplicitIntersection => "formula_implicit_intersection",
        /// The formula of a cell is longer than Excel allows; `hint` is
        /// empty and `max` is the most UTF-16 code units, 8192.
        FormulaTooLong => "formula_too_long",
        /// The `array` of a formula cell is a range whose top-left cell is not
        /// the cell the formula is written in; `hint` is that cell.
        ArrayNotAtCell => "array_not_at_cell",
    }

    /// Why the engine refuses an op that is valid: what `op_refused`
    /// reports, because of what the workbook holds. `hint` of the diagnostic
    /// is the value of the workbook that decided it.
    OpRefusal {
        /// The package's core properties relationship targets outside the
        /// package, so there is no part to write the dates to; `hint` is its
        /// target.
        CorePropertiesExternal => "core_properties_external",
        /// The package's relationships are not all known, so a relationship
        /// to a core properties part cannot be added without risking a
        /// repeated `Id`; `hint` is the source of the relationship.
        RelationshipsUnknown => "relationships_unknown",
        /// A position is 0, and positions count from 1.
        PositionFromOne => "position_from_one",
        /// A position is past the end of the sheets; `max` is the largest
        /// position the op may give.
        PositionOutOfRange => "position_out_of_range",
        /// No sheet has the name the op gives (letter case aside).
        SheetMissing => "sheet_missing",
        /// A sheet name Excel does not take; `hint` is the first rule it
        /// breaks: `empty`, `too_long`, `character`, `apostrophe`, `control`
        /// or `reserved`.
        SheetNameInvalid => "sheet_name_invalid",
        /// A sheet name another sheet has (letter case aside); `hint` is
        /// the other sheet's name.
        SheetNameTaken => "sheet_name_taken",
        /// The op deletes the only sheet of the workbook.
        LastSheet => "last_sheet",
        /// The op would leave the workbook no visible sheet.
        LastVisibleSheet => "last_visible_sheet",
        /// The op makes a hidden or very hidden sheet the active sheet.
        SheetHidden => "sheet_hidden",
        /// The largest `sheetId` of the workbook is the greatest number it
        /// can be, so a new sheet has none.
        SheetIdExhausted => "sheet_id_exhausted",
        /// A defined name a formula cannot name or Excel does not take;
        /// `hint` is the first rule it breaks: `character`, `xml`,
        /// `too_long`, `reference`, `boolean`, `reserved_prefix` or
        /// `builtin_scope`.
        DefinedNameInvalid => "defined_name_invalid",
        /// A defined name a table has (letter case aside); `hint` is the
        /// table's name.
        DefinedNameTable => "defined_name_table",
        /// No defined name of that scope has the name (letter case aside).
        DefinedNameMissing => "defined_name_missing",
        /// The workbook already holds as many defined names as it can.
        DefinedNamesTooMany => "defined_names_too_many",
        /// A formula that cannot be read whole.
        FormulaMalformed => "formula_malformed",
        /// A formula names a sheet of this workbook that the workbook does
        /// not have; `hint` is the sheet's name as the formula writes it.
        FormulaSheetMissing => "formula_sheet_missing",
        /// A `rows` op names a sheet that is in the workbook, and `rows`
        /// writes only the rows of a sheet the session added.
        RowsOnExistingSheet => "rows_on_existing_sheet",
        /// A `cell` op is not after what was written in the sheet: its row is
        /// not after the last row written, or it is in the row open for
        /// cells and not in a column after the last cell's. `lastRow` is
        /// the last row written, and `lastColumn` the last cell's column
        /// when the row is that row.
        CellBehindRows => "cell_behind_rows",
        /// A row of a `rows`, `appendRows` or `replaceRows` op is not after
        /// the last row written or, for the first row of an `appendRows` op,
        /// the last row of the sheet (with the rows an earlier `appendRows`
        /// op gave, with or without a cell): `row` is its number and
        /// `lastRow` the last row's.
        RowOutOfOrder => "row_out_of_order",
        /// A date, time, date-time or elapsed time has no serial date-time in
        /// the date system of the workbook: before the first day of the
        /// system, or past 9999-12-31T23:59:59.999.
        DateOutOfRange => "date_out_of_range",
        /// A `merge` range overlaps one merged before it in the same sheet,
        /// one the sheet had in the workbook included; `hint` is the range it
        /// overlaps. Found when the workbook is saved, after every `unmerge`
        /// (a range an `unmerge` removed is not compared), so another fault of
        /// a later op may be reported first. When several pairs overlap, it is
        /// the first pair found when the ranges are taken from the top row of
        /// the sheet down. A `merge` with `clearValues` for a sheet the
        /// workbook had is checked when its op is applied, against the ranges
        /// the sheet holds at that point (the ranges of the part and of the
        /// earlier `merge` ops with `clearValues`).
        MergeOverlap => "merge_overlap",
        /// The sheets of the session would hold more than `max` merged ranges
        /// in all.
        MergesTooMany => "merges_too_many",
        /// A `rows` or `cell` op for a sheet the session added, or an
        /// `appendRows` or `replaceRows` op for a sheet the workbook had,
        /// would be the first to write rows to that sheet, and the session
        /// already writes rows to `max` sheets, the most it may. A sheet that
        /// is deleted is not counted, and a `cell` op for a sheet the workbook
        /// had does not make that sheet count.
        SheetsWithRowsTooMany => "sheets_with_rows_too_many",
        /// A `columnWidth` op would leave the sheets of the session with more
        /// than `max` ranges of columns that have a width in all.
        ColumnWidthsTooMany => "column_widths_too_many",
        /// A `merge` op has `clearValues` for a sheet the session added,
        /// which holds no values to clear.
        ClearOnAddedSheet => "clear_on_added_sheet",
        /// A `columnWidth` op has a `width` of `null` for a sheet the session
        /// added, which has no width to reset.
        WidthResetOnAddedSheet => "width_reset_on_added_sheet",
        /// A `cell` op has `replaceFormat` for a sheet the session added,
        /// which has no cell format to replace.
        FormatReplaceOnAddedSheet => "format_replace_on_added_sheet",
        /// A style is used in a Strict workbook that has no styles part, and
        /// the part the engine would add is Transitional.
        StylesMissingStrict => "styles_missing_strict",
        /// The styles part would hold more of an item than it may; `hint` is
        /// the item (`cell_formats`, `fonts`, `fills`, `borders` or
        /// `number_formats`) and `max` the number.
        StyleItemsTooMany => "style_items_too_many",
        /// A `merge` range of a sheet the workbook has overlaps a table of the
        /// sheet; `hint` is the table's `ref`. Found when the workbook is
        /// saved, or, for a `merge` with `clearValues`, when its op is
        /// applied.
        MergeTable => "merge_table",
        /// An `unmerge` range is not a range the sheet merges, with these
        /// corners: not one of the workbook's, and not one an earlier `merge`
        /// op gave and no `unmerge` removed.
        MergeMissing => "merge_missing",
        /// An op for the cells and the layout of a worksheet names a sheet of
        /// the workbook that is not a worksheet (a chartsheet, a dialogsheet
        /// or a macro sheet).
        NotWorksheet => "not_worksheet",
        /// A `rowHeight` op would leave the sheets of the session with more
        /// than `max` rows that have a height set by an op, in all.
        RowHeightsTooMany => "row_heights_too_many",
        /// An `unmerge` op names a sheet the session added, which has no
        /// merged range of the workbook to remove.
        UnmergeOnAddedSheet => "unmerge_on_added_sheet",
        /// A `rowHeight` op names a sheet the session added, whose rows take
        /// their height from their `height` in `rows`; `hint` is `height`.
        RowHeightOnAddedSheet => "row_height_on_added_sheet",
        /// An `unprotectSheet` op names a sheet the session added, which has
        /// no protection of the workbook to remove.
        UnprotectOnAddedSheet => "unprotect_on_added_sheet",
        /// The metadata part of the workbook, which a dynamic array formula
        /// needs, cannot be read; `hint` is the name of the part.
        MetadataUnreadable => "metadata_unreadable",
        /// A `cell` op wrote a value to, or a `merge` op with `clearValues`
        /// cleared, a cell of a sheet the workbook had that a formula of the
        /// sheet owns (the cell of a shared formula that has its `ref`, a cell
        /// of an array formula's `ref` other than its top-left one, or a cell
        /// of a data table's `ref`); `hint` is the formula's range. Found when
        /// the workbook is saved.
        CellInFormula => "cell_in_formula",
        /// An `appendRows` or `replaceRows` op names a sheet the session added.
        /// The rows of a sheet the session added are written by `rows`; `hint`
        /// is `rows`.
        RowsOnAddedSheet => "rows_on_added_sheet",
        /// A `cell`, `rowHeight` or `merge` with `clearValues` op for a sheet
        /// the workbook had writes to a row that is not above the first row an
        /// `appendRows` op wrote to that sheet: `row` is the row the op writes
        /// to (for `merge`, the last row of its range) and `firstRow` the first
        /// row the `appendRows` ops wrote.
        RowInAppendedRows => "row_in_appended_rows",
        /// An op that changes the rows of a sheet the workbook had (`cell`,
        /// `rowHeight`, `appendRows` or `merge` with `clearValues`) names a
        /// sheet of the workbook whose rows a `replaceRows` op replaced.
        RowsReplaced => "rows_replaced",
        /// A `replaceRows` op names a sheet of the workbook whose rows an
        /// earlier `cell`, `rowHeight`, `appendRows` or `merge` with
        /// `clearValues` op changed.
        RowsEdited => "rows_edited",
        /// A `cell` op that writes a value (any tag, `value: null` included)
        /// to a cell of the header rows of a table of a sheet the workbook
        /// had, or a `replaceRows` op for a sheet that has a table with a
        /// header row, which replaces the header cells too; `hint` is the
        /// `ref` of the table.
        TableHeader => "table_header",
    }
}
