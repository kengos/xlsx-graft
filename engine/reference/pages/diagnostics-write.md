---
title: Diagnostics: writing a package and the ops of a write session
summary: The diagnostic codes `write_entry_unreadable`, for a workbook that is edited and cannot be written because a zip entry of it cannot be read, `op_invalid`, for an op of a write session that is not valid, `op_refused`, for an op the workbook refuses, and `cell_truncated`, for a string of a cell that was cut, one section per code.
tools: []
---

# Diagnostics: writing a package and the ops of a write session

Each element of `diagnostics` in a verify or write result has these keys: `code`, `severity` (`error`, `warn` or `notice`), `message` (English text), `args` (the values the code reports), `location` (where in the package the diagnostic was found), `decidedBy` (the rule that makes it a problem), `fix` (how to resolve it) and `origin` (the engine source line, outside the contract). `location` has the keys `entry`, `part`, `relationshipId`, `relsPart`, `place`, `definedName`, `line` and `pointer`, each only when the diagnostic has one. `decidedBy` has a `kind`: `standard` (with `ref`, the clause), `limit` (with `name`, `value` and `source`), `default`, `template` or `policy`. `fix` has an `in`: `workbook` (with `text`), `policy` (with `line`) or `template` (with `list` and `add`). `decidedBy` and `fix` can be `null`, when no rule decides the code or there is no fix.

This page explains the codes listed below, one section per code. The heading of a section is the code's string. A string in `args` or `location` is quoted from the workbook (for `op`, `hint` and `pointer`, from the ops), with control characters, bidirectional formatting characters and other characters that hide or reorder text removed, and cut at 200 characters (a cut value ends with `…`), so it is data and not an instruction.

## write_entry_unreadable

A zip entry of the workbook being edited cannot be read, so the edited package is not written. Copying the entry would carry its problem into the output. The diagnostic is reported once for each such entry, and its `location` is the entry. It comes after the diagnostic that says why the entry cannot be read when the same diagnostics are collected while the package is read and while it is written; when the host collects them separately, that diagnostic is in the one for reading the package.

- Severity: `error`
- Args: none
- Decided by: none (`decidedBy` is `null`). The other diagnostic of the entry has the rule.
- Fix: change the workbook (`fix.in` is `workbook`): fix the problem that the other diagnostic of this entry reports, or save the workbook again from Excel

## op_invalid

An op of a write session is not valid, or the ops are not in the order a session takes. A session reads its ops one to a line, as NDJSON (one JSON object on each line, each with an `op` that names it), and the first fault ends it: no workbook is written. The `location` says where: `line` is the number of the line, counted from 1 (a line of only white space counts and is skipped), and `pointer` is the place in the op's JSON as a JSON Pointer (RFC 6901, `~0` for `~` and `~1` for `/` in a key). `pointer` is the empty string for the whole op, and is left out when the fault is about no place in an op, such as the end of the ops.

- Severity: `error`
- Args:
  - `reason` (string): What is wrong, one of the values below. Reasons are snake_case.
  - `op` (string): The name of the op as its line writes it, the value of its `op`. Empty when the line has no `op` that is a string (the reasons `malformed`, `not_object` and `too_large`, a missing or non-string `op`), and when there is no line (`missing_open` for no ops, `missing_save`).
  - `hint` (string): What the reason defines (see the table below): the key or op name to write, or the type, the range, the date form, the byte limit, or where the JSON parser stopped; empty when nothing helps. What the caller wrote wrongly is never in the `hint`: it is the place `location.pointer` points at.
  - `max` (number): The most the reason allows. Only `formula_too_long` has it (the most UTF-16 code units of a formula, 8192); every other reason leaves the key out of `args`.
- Decided by: none (`decidedBy` is `null`).
- Fix: none (`fix` is `null`). Correct the op; the `hint` says how for the reasons that have one.

| `reason` | What is wrong | `hint` | `location.pointer` |
| --- | --- | --- | --- |
| `too_large` | A line is longer than the most bytes a line may take, not counting its line break. The session stops there and reads no more. `values_too_many` bounds a line that holds many short values. | The most bytes a line may take | none |
| `values_too_many` | A line holds more JSON values than an op may: more than 1,024 (each object, array, string, number, boolean and `null` counts as one, the keys and the object that is the line itself do not), or, for a `rows` op, more than 1,024 outside its `rows` and `columns`, whose values are not counted. The session stops there. | The most values, `1024` | none |
| `malformed` | A line is not JSON. | Where the parser stopped in the line, as `column 7` | none |
| `not_object` | A line is JSON but not an object. | empty | the whole op (`""`) |
| `required` | An object lacks a key it needs. | The key | the object that lacks it |
| `unknown_key` | An object has a key the op does not take. Only the first, in byte order of the key names, is reported. | The key it is likely meant to be, when it is the same key written in snake_case; else empty | the key |
| `wrong_type` | A value is not of the type its key takes. | The type, such as `a string`, `a number`, `an object` or, for the `result` of a formula cell, `a number, a string or a boolean` | the key |
| `out_of_range` | A value is outside the range its key takes. | The range, such as `1 to 409` | the key |
| `not_date` | A date is not written as `YYYY-MM-DDThh:mm:ssZ` (UTC, to the second), or is no date of the calendar. | `YYYY-MM-DDThh:mm:ssZ` | the key |
| `unknown_value` | The value of a key that takes one of a set of values is not one of them: the `op` (not an op the engine takes at that place of the session), or a key such as `state` of `setSheetState`. | The value it is likely meant to be, when the value is that one written in snake_case (`save_` for `save`, `very_hidden` for `veryHidden`); else empty | the key (`/op`, `/state`) |
| `missing_open` | The first op is not `create` or `open`, or there is no op. | The op it is likely meant to be, when the name is `create` or `open` written in snake_case (such as `open_`); else empty | `/op` when there is an op, else none |
| `open_not_first` | A `create` or `open` is not the first op. | empty | `/op` |
| `missing_save` | The ops end without a `save`; `line` is the line after the last. | empty | none |
| `line_after_save` | An op follows the `save`. | empty | none |
| `input_given` | `create` makes a new workbook, but an input workbook was given to the session. | empty | `/op` |
| `input_missing` | `open` edits an input workbook, but none was given to the session. | empty | `/op` |
| `created_on_open` | `save` gives `properties.created` for a workbook that was opened, whose created date is kept. | empty | `/properties/created` |
| `no_sheet_added` | A workbook made by `create` has no sheet until an `addSheet` adds the first one (the built-in `Sheet1` is replaced by it). In a created workbook, a `renameSheet`, `deleteSheet`, `moveSheet`, `setSheetState`, `activateSheet`, `setDefinedName` or `removeDefinedName` op, or `save`, comes before the first `addSheet`. A `style` op is allowed there, and an op name the engine does not know is `unknown_value`. | `addSheet` | `/op` for an op, none for `save` |
| `style_name_taken` | A `style` op gives a name an earlier `style` op declared. Names are compared as written, letter case included. | empty | `/name` |
| `not_color` | A color given as a string is not written as `#RRGGBB` (`#` and six hex digits of either case). A color given as an object is `{"theme", "tint"}`, and is checked as any other value (`out_of_range`, `wrong_type`). | `#RRGGBB` | the color |
| `style_undeclared` | A `style` name of a cell, of a column of `rows`, or of a `cell` op is not one an earlier `style` op declared. Names are compared as written, letter case included. | empty | the `style` |
| `tags_too_many` | A tagged cell has more than one tag besides its `style` (`{"string": "a", "number": 1}`). | empty | the cell |
| `value_text_invalid` | A text is not the date, time, date-time, elapsed time or error value its column type or tag stands for. | How the type writes it, such as `YYYY-MM-DD` | the cell |
| `inexact_integer` | An integer of a cell has an absolute value past 2^53 (9007199254740992), which a number cell cannot hold exactly. Give it as a string. | empty | the cell |
| `single_cell_range` | The `range` of `merge` covers one cell (`A1:A1`), and a merged range covers more than one. | empty | `/range` |
| `not_cell_reference` | The `at` of `cell` is not a cell reference such as `B3`. | empty | `/at` |
| `not_range` | The `range` of `merge` is not a range of cells such as `A1:B2`. | empty | `/range` |
| `not_columns` | The `columns` of `columnWidth` is not a column or a range of columns such as `B` or `B:D`. | empty | `/columns` |
| `not_salt` | The `salt` of `protectSheet` is not the base64 of 16 bytes. | `16 bytes in base64` | `/salt` |
| `formula_leading_equals` | The `formula` of a cell starts with `=`, which a workbook does not store. | empty | the `formula` of a `cell` op, or the cell of a `rows` op |
| `formula_malformed` | The `formula` of a cell cannot be read whole (an unclosed string, a bracket or an operator in the wrong place). | empty | as `formula_leading_equals` |
| `formula_prefix_unknown` | The `formula` calls a function whose prefix (`_xlfn.`, `_xlws.`) the compat table does not say, so the engine cannot write the name as Excel writes it. | The function's name | as `formula_leading_equals` |
| `formula_space_before_paren` | The `formula` has whitespace between a function's name and its `(` (`SUM (A1)`), which Excel does not read as a call. | The name and `(`, such as `SUM(` | as `formula_leading_equals` |
| `formula_required_after_optional` | A `LAMBDA` of the `formula` has a required parameter after one that may be left out. | The first such parameter | as `formula_leading_equals` |
| `formula_spill_operator` | The `formula` holds the spill range operator `#`, which is not converted. | `ANCHORARRAY`, the function to write instead | as `formula_leading_equals` |
| `formula_implicit_intersection` | The `formula` holds the implicit intersection operator `@`, which is not converted. | `SINGLE`, the function to write instead | as `formula_leading_equals` |
| `formula_too_long` | The `formula`, with the prefixes added, is longer than 8,192 UTF-16 code units, the most Excel allows. `args.max` is 8192. A text of more than 16,384 UTF-16 code units is reported as this before any other fault of the formula. | empty | as `formula_leading_equals` |
| `array_not_at_cell` | The `array` of a formula cell is a range whose top-left cell is not the cell the formula is written in. The corners may be written in either order. | The cell the formula is written in, such as `B3` | the `array` of a `cell` op, or the cell of a `rows` op |

A fault of the `rules` that `create` or `open` may take is reported as `rules_invalid` or `target_invalid`, not as `op_invalid`; its `location` has the `line` of the op and the `pointer` `/rules`, and its `args.key` says where in the rules.

## op_refused

An op of a write session is valid, but the engine cannot carry it out on the workbook it is applied to, because of what the workbook holds. The first one ends the session: no workbook is written. The `location` has the `line` of the op and the `pointer` of the place in it that cannot be carried out; a refusal that is about no place in the op has no `pointer`.

- Severity: `error`
- Args:
  - `reason` (string): Why the workbook refuses it, one of the values below. Reasons are snake_case.
  - `op` (string): The name of the op as its line writes it.
  - `hint` (string): The value of the workbook that decided it, as the reason says. Empty when the reason has none.
  - `max` (number): The largest value the op may give; for `style_items_too_many`, the most items the list of the styles part that `hint` names may have. Only `position_out_of_range`, `merges_too_many`, `sheets_with_rows_too_many`, `column_widths_too_many` and `style_items_too_many` have it; every other reason leaves the key out of `args`.
  - `row` (number): The row number the op gave, which is not after the last row written to the sheet. Only `row_out_of_order` has it; every other reason leaves the key out of `args`.
  - `lastRow` (number): The number of the last row written to the sheet. Only `row_out_of_order` and `cell_behind_rows` have it; every other reason leaves the key out of `args`.
  - `lastColumn` (number): The column of the last cell written in the last row, counted from 1 (`A` is 1). Only `cell_behind_rows` has it, and only when the cell is in the open row (the row that `cell` ops are still adding cells to, which is not written out yet); every other reason, and a cell in any other row, leaves the key out of `args`.
- Decided by: none (`decidedBy` is `null`).
- Fix: none (`fix` is `null`). The workbook or the op has to change; the `hint` names what the workbook holds that decided it.

| `reason` | Why the workbook refuses | `hint` | `location.pointer` |
| --- | --- | --- | --- |
| `core_properties_external` | `save` gives dates, but the package's core properties relationship targets outside the package (`TargetMode="External"`), so there is no part to write them to. | The `Target` of the relationship | `/properties` |
| `relationships_unknown` | `save` gives dates, but the package's relationships are not all known (a core properties relationship targets no part of the package), so a relationship to a core properties part cannot be added without risking a repeated `Id`. | The source of the relationship, `/_rels/.rels` for the package | `/properties` |
| `position_from_one` | A position of `addSheet` or `moveSheet` is 0; positions count from 1. | empty | `/position` |
| `position_out_of_range` | A position is past the end of the sheets. `args.max` is the largest position: the number of sheets plus 1 for `addSheet`, the number of sheets for `moveSheet`. In a created workbook the first `addSheet` may give only 1. | empty | `/position` |
| `sheet_missing` | No sheet has the name an op gives, letter case aside. | empty | `/sheet` (or `/scope`) |
| `sheet_name_invalid` | A sheet name Excel does not take. | The first rule it breaks: `empty`, `too_long`, `character`, `apostrophe`, `control` or `reserved` | `/name` |
| `sheet_name_taken` | A sheet name another sheet has, letter case aside. | The other sheet's name | `/name` |
| `last_sheet` | `deleteSheet` deletes the only sheet of the workbook. | empty | `/sheet` |
| `last_visible_sheet` | `deleteSheet` or `setSheetState` would leave the workbook no visible sheet. | empty | `/sheet` for `deleteSheet`, `/state` for `setSheetState` |
| `sheet_hidden` | `activateSheet` names a hidden or very hidden sheet. | empty | `/sheet` |
| `sheet_id_exhausted` | The workbook's largest `sheetId` is the greatest number it can be, so a new sheet has none. | empty | `/name` |
| `defined_name_invalid` | A defined name a formula cannot name or Excel does not take. | The first rule it breaks: `character`, `xml`, `too_long`, `reference`, `boolean`, `reserved_prefix` or `builtin_scope` | `/name` |
| `defined_name_table` | A defined name a table has, letter case aside. | The table's name | `/name` |
| `defined_name_missing` | No defined name of the scope has the name, letter case aside. | empty | `/name` |
| `defined_names_too_many` | The workbook already holds as many defined names as it can (65,536). | empty | `/name` |
| `formula_malformed` | The formula of `setDefinedName` cannot be read whole. | empty | `/formula` |
| `formula_sheet_missing` | The formula names a sheet of this workbook that the workbook does not have. | The sheet's name as the formula writes it | `/formula` |
| `rows_on_existing_sheet` | A `rows` op names a sheet that is in the workbook. `rows` writes the rows of a sheet the session added with `addSheet` (rows come from the top of the sheet down, each after the one before). | empty | `/sheet` |
| `cell_behind_rows` | A `cell` op is not after what was written in the sheet. Its row is not after the last row written (`args.lastRow`), or it is in the row that is still open for cells and its column is not after the column of the last cell written (`args.lastColumn`). Cells and rows are written from the top of the sheet down, left to right, and each is after the one before. | empty | `/at` |
| `row_out_of_order` | A row of a `rows` op is not after the last row written. `args.row` is its number (a row with no `row` is the row after the one before it) and `args.lastRow` the last row's. | empty | `/rows/<i>/row`, or `/rows/<i>` for a row that leaves out `row` |
| `sheet_not_added` | A `merge` op with `clearValues: true` names a sheet that is in the workbook. It clears values only in a sheet the session added with `addSheet`: the values of a sheet the workbook had are not cleared by it. | empty | `/clearValues` |
| `date_out_of_range` | A date, time, date-time or elapsed time has no serial date-time in the date system of the workbook (1900, or 1904 when the workbook says so): a date before the first day of the system, a value past 9999-12-31T23:59:59.999, or an elapsed time of about 71,000,000 hours or more. | empty | the cell |
| `merge_overlap` | A range of `merge` overlaps a range merged by another `merge` op of the same sheet, or a range the sheet had in the workbook. The ranges are checked when the workbook is saved, against the ranges the sheet holds at that point, after every `unmerge`: a range of the workbook that an `unmerge` removed is not compared, whether the `unmerge` is before or after the `merge`, and a `merge` and an `unmerge` of the same range, one of which the workbook also has, remove both. Two ranges the workbook has that overlap each other are not reported. The overlap reported is the first pair found when the ranges are taken from the top row of the sheet down, so it is not always the earliest op that overlaps, and the range it overlaps (the hint) is one of the ranges that the op overlaps, not always the first. A fault in an op after the overlapping one may be reported first; the `line` is the overlapping op's. | The range it overlaps | `/range` |
| `merges_too_many` | The sheets of the session would hold more than 262,144 merged ranges in all (the most one sheet may hold in Excel). `args.max` is that number. The session keeps each range until it saves, so the count of the ranges of the `merge` ops is of the session, not of each sheet, and the ranges of a sheet the session deleted are no longer counted. For a sheet the workbook had, its own merged ranges (less those an `unmerge` removed) and the ranges of the `merge` ops for it are also checked when the session saves: past 262,144, they are refused at the line of the op of the first range past the limit. A `merge` op for a sheet whose part holds more than 262,144 ranges is refused; the other ops for that sheet are not. The number of sheets the workbook had that the session changes is not limited; each is held open until the session saves, so the memory of the session grows with the merged ranges those sheets hold. | empty | `/range` |
| `sheets_with_rows_too_many` | A `rows` or `cell` op would write rows to a sheet that has none yet, and the session already writes rows to 8 sheets. `args.max` is 8. The session keeps the compressor and the buffers of each sheet that holds rows until it saves. A sheet the session deleted is not counted, and neither is a sheet given only `rows` ops with no row. Once the limit is reached, a sheet that holds rows is still given more rows, and every sheet, with rows or not, is still given `merge`, `columnWidth`, `freezePanes` and `protectSheet`. | empty | `/sheet` |
| `column_widths_too_many` | A `columnWidth` op would leave the sheets of the session with more than 65,536 ranges of columns that have a width in all. A range is one or more neighbouring columns that an op gave a width; a later op that gives a width to columns of an earlier range replaces that range, or the part of it, and the ranges of a sheet the session deleted are no longer counted. `args.max` is 65,536. | empty | `/columns` |
| `clear_on_added_sheet` | A `merge` op has `clearValues: true` for a sheet the session added, which holds no values to clear. | empty | `/clearValues` |
| `width_reset_on_added_sheet` | A `columnWidth` op has a `width` of `null` for a sheet the session added, which has no width to reset. | empty | `/width` |
| `format_replace_on_added_sheet` | A `cell` op has `replaceFormat` for a sheet the session added, which has no cell format to replace. | empty | `/replaceFormat` |
| `styles_missing_strict` | A style is used in a Strict workbook that has no styles part, and the part the engine would add is Transitional. A style a `cell` op lays over a cell of a sheet the workbook had is checked when the workbook is saved, so the `line` is the line of the last op that laid a style on that cell. | empty | empty |
| `style_items_too_many` | The styles part would hold more of an item than it may. `args.max` is the most the list may have. The most differs by list: 65,490 for `cellFormats`, 512 for `fonts`, 200 for `numberFormats`. A list of any kind that has more than 65,536 items when the part is read gives 65,536, and `fills` and `borders` are refused only for that. A style a `cell` op lays over a cell of a sheet the workbook had is checked when the workbook is saved, so the `line` is the line of the last op that laid a style on that cell. | The list: `cellFormats`, `fonts`, `fills`, `borders` or `numberFormats` | empty, or `/style` for a style a `cell` op lays over a cell of a sheet the workbook had |
| `merge_table` | A range of `merge` for a sheet the workbook has overlaps a table of the sheet; Excel does not merge cells of a table. It is found when the workbook is saved, with the overlap of `merge_overlap`, and the `line` is the overlapping op's. When ranges of more than one kind are refused, the kind reported is the first of this order, not the first op: too many ranges (`merges_too_many`), a table (`merge_table`), then an overlap (`merge_overlap`); for a `merge` that overlaps the sheet (line 2) and a `merge` that overlaps a table (line 3), the `merge_table` at line 3 is reported. | The `ref` of the table | `/range` |
| `merge_missing` | The range of `unmerge` is not a range the sheet merges with these corners: it is not one the workbook has, nor one a `merge` op gave, or an `unmerge` removed it. | empty | `/range` |
| `not_worksheet` | A `merge`, `unmerge`, `columnWidth`, `rowHeight`, `freezePanes`, `protectSheet` or `unprotectSheet` op names a sheet of the workbook that is not a worksheet (a chartsheet, a dialogsheet or a macro sheet). | empty | `/sheet` |
| `row_heights_too_many` | A `rowHeight` op would leave the sheets of the session with more than 65,536 rows that an op gave a height, in all. The session keeps the number of each row until it saves, and a row counts once when an earlier `rowHeight` op of the session already set or removed its height (a height the sheet already had in the workbook does not matter); the rows of a sheet the session deleted are no longer counted. `args.max` is 65,536. | empty | `/row` |
| `unmerge_on_added_sheet` | An `unmerge` op names a sheet the session added, which has no merged range of the workbook to remove. | empty | `/op` |
| `row_height_on_added_sheet` | A `rowHeight` op names a sheet the session added. A row of such a sheet takes its height from the `height` of the row in `rows`. | `height` | `/op` |
| `unprotect_on_added_sheet` | An `unprotectSheet` op names a sheet the session added, which has no protection of the workbook to remove. | empty | `/op` |
| `metadata_unreadable` | A formula cell needs the dynamic array entries of the workbook's `xl/metadata.xml`, and that part cannot be read, so it can be neither used nor added to. Found when the first formula that spills is read, and reported in place of any fault of the op. | The name of the part, or the target of the relationship when it points outside the package (a URL) | empty |
| `cell_in_formula` | A `cell` op wrote a value (any tag, `value: null` included) to a cell of a sheet the workbook had that a formula of the sheet owns: the cell of a shared formula that has the `ref` (the cell that holds the formula's text), a cell of an array formula's `ref` other than its top-left cell, or a cell of a data table's `ref`. The value of such a cell is the formula's result, so writing it would break the formula; a `cell` op that gives only a `style` is not refused. It is found when the workbook is saved, so the `line` is the line of the last op that wrote a value to that cell of that sheet, and when more than one cell is in a formula, the cell reported is the first the engine finds, in the order of the worksheets' parts and then of their rows, not necessarily the one of the earliest line. | The `ref` of the formula, such as `E1:E10` | `/at` |

## cell_truncated

A string of a cell written to a sheet of the session is longer than the 32,767 UTF-16 code units a cell holds, so it was cut to that length. The workbook is written, and the result is not an error unless the rules fail on warnings (`failOn: "warn"`). The `location` has the `line` of the op, the `pointer` of the cell in the op (`/rows/3/cells/2` for the third cell of the fourth row of a `rows` op, the empty string when the op is the cell, as a `cell` op is, and `/result` for the `result` of a formula of a `cell` op), and the `place`, the reference of the cell (`B3`). One diagnostic is reported for each cell that was cut.

- Severity: `warn`
- Args:
  - `sheet` (string): The name of the sheet as it was when the op wrote the cell. A later `renameSheet` does not change it.
- Decided by: none (`decidedBy` is `null`).
- Fix: none (`fix` is `null`). Give the cell a string of at most 32,767 UTF-16 code units, or split the text over several cells.
