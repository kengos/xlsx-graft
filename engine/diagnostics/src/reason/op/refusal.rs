//! The reasons of `op_refused`, the diagnostic about an op of a write session
//! that is valid and that the workbook does not take.

use super::{ArgValue, Serialize, Serializer, fmt};

reasons! {
    /// Why the engine refuses an op that is valid: what `op_refused`
    /// reports, because of what the workbook holds. `hint` of the diagnostic
    /// is the value of the workbook that decided it.
    OpRefusal {
        /// The package's core properties relationship targets outside the
        /// package, so there is no part to write the dates to; `hint` is its
        /// target.
        CorePropertiesExternal => "core_properties_external",
        /// The relationships of the package, of the workbook part or of a
        /// worksheet are not all known, so a relationship (to a core properties
        /// part, a styles part or a table part) cannot be added to them without
        /// risking a repeated `Id`; `hint` is the part that holds them.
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
        /// or `reserved`. For an `autoFilter` op, the name the workbook gives
        /// the sheet holds a character a formula cannot name the sheet with,
        /// and `hint` is `character`.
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
        /// table's name. For an `autoFilter` op, the defined name is the one
        /// Excel keeps the range of a filter in, `_xlnm._FilterDatabase`.
        DefinedNameTable => "defined_name_table",
        /// No defined name of that scope has the name (letter case aside).
        DefinedNameMissing => "defined_name_missing",
        /// The workbook already holds as many defined names as it can.
        DefinedNamesTooMany => "defined_names_too_many",
        /// The formula of a defined name starts with `=`, which a workbook does
        /// not store.
        FormulaLeadingEquals => "formula_leading_equals",
        /// A formula that cannot be read whole, or is empty or only white
        /// space.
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
        /// A `merge` range overlaps a table of the sheet, one of the workbook
        /// (with the range it has after a `replaceRows` op) or one an
        /// `addTable` op added; `hint` is the table's range. Found when the
        /// workbook is saved, or, for a `merge` with `clearValues` that
        /// overlaps a table of the workbook, when its op is applied.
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
        /// of a data table's `ref`), or a header cell of an `addTable` op is
        /// such a cell; `hint` is the formula's range. Found when the workbook
        /// is saved.
        CellInFormula => "cell_in_formula",
        /// An `appendRows` or `replaceRows` op names a sheet the session added.
        /// The rows of a sheet the session added are written by `rows`; `hint`
        /// is `rows`.
        RowsOnAddedSheet => "rows_on_added_sheet",
        /// A `cell`, `addTable`, `rowHeight` or `merge` with `clearValues` op
        /// for a sheet the workbook had writes to a row that is not above the
        /// first row an `appendRows` op wrote to that sheet: `row` is the row
        /// the op writes to (for `merge`, the last row of its range) and
        /// `firstRow` the first row the `appendRows` ops wrote.
        RowInAppendedRows => "row_in_appended_rows",
        /// An op that changes the rows of a sheet the workbook had (`cell`,
        /// `addTable`, `rowHeight`, `appendRows` or `merge` with `clearValues`)
        /// names a sheet of the workbook whose rows a `replaceRows` op
        /// replaced.
        RowsReplaced => "rows_replaced",
        /// A `replaceRows` op names a sheet of the workbook whose rows an
        /// earlier `cell`, `addTable`, `rowHeight`, `appendRows` or `merge`
        /// with `clearValues` op changed.
        RowsEdited => "rows_edited",
        /// A `cell` op that writes a value (any tag, `value: null` included)
        /// to a cell of the header rows of a table of a sheet the workbook
        /// had, or a `replaceRows` op for a sheet that has a table with a
        /// header row, when it is not the one table of the sheet, its range
        /// cannot change (that of a table whose part another relationship of
        /// the package targets cannot), or the rows do not hold the names of
        /// its columns in its header row (found when the workbook is saved);
        /// `hint` is the `ref` of the table. Or a `cell` op that writes a value
        /// to a header cell of a table an `addTable` op added to such a sheet,
        /// or a `merge` op with `clearValues` that would clear one; `hint` is
        /// then the range of the header.
        TableHeader => "table_header",
        /// The `range` of an `autoFilter` op shares a cell with a table of the
        /// sheet, which has a filter of its own; `hint` is the table's range.
        /// Or the table of an `addTable` op shares a cell with the auto filter
        /// the sheet had in the workbook, or the range a table has after a
        /// `replaceRows` op does; `hint` is the filter's range. Found when the
        /// workbook is saved, for the last `autoFilter` op of the sheet.
        AutoFilterTable => "auto_filter_table",
        /// The `name` of an `addTable` op is not a name a table may have; the
        /// rules, and so `hint`, are those of `defined_name_invalid` for a name
        /// scoped to the workbook.
        TableNameInvalid => "table_name_invalid",
        /// The `name` of an `addTable` op is the name of a table of the
        /// workbook or of the session, or of a defined name of any scope
        /// (letter case aside); `hint` is that name.
        TableNameTaken => "table_name_taken",
        /// The table of an `addTable` op shares a cell with another table of
        /// the sheet; `hint` is the other table's range. Of two tables the
        /// session added, it is reported for the later op. Found when the
        /// workbook is saved.
        TableOverlap => "table_overlap",
        /// The table of an `addTable` op, or the range a table has after a
        /// `replaceRows` op, shares a cell with a range the sheet merged in the
        /// workbook; `hint` is the merged range. Found when the workbook is
        /// saved. A range that a `merge` op merged is `merge_table` for the
        /// `merge` op.
        TableMerge => "table_merge",
        /// The session would add more than `max` tables in all. The tables of a
        /// sheet that is deleted are not counted.
        TablesTooMany => "tables_too_many",
        /// The tables the session adds would have more than `max` columns in
        /// all. The tables of a sheet that is deleted are not counted.
        TableColumnsTooMany => "table_columns_too_many",
        /// A row of a `replaceRows` op has an array formula, or a formula that
        /// spills, whose range is in a column of the table that gets the rows;
        /// `hint` is the range the table would have. Found when the workbook is
        /// saved.
        TableArray => "table_array",
    }
}
