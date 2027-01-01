---
title: Write ops for tables and filters
summary: The write ops for a table and for the filter of a sheet - addTable, which adds a table with its header row to the sheet its `sheet` names, and autoFilter, which gives that sheet the filter buttons of a range or removes them - and what the ops that write rows do to a table the workbook had.
tools: []
---

# Write ops for tables and filters

The ops of this page name the sheet they write to as `sheet`: one the session added with `addSheet`, or one the workbook had (an opened workbook's). A sheet that is not a worksheet (a chartsheet, a dialogsheet or a macro sheet) is `not_worksheet`.

This is a session that adds two sheets. On the first it adds a table, whose rows are the ones the `rows` op after it writes. On the second it writes four rows and gives their range the filter buttons.

```ndjson
{"op":"create"}
{"op":"addSheet","name":"Report"}
{"op":"addTable","sheet":"Report","name":"Sales","at":"A1","columns":["Item","Amount"]}
{"op":"rows","sheet":"Report","rows":[{"cells":["a",1]},{"cells":["b",2]}]}
{"op":"addSheet","name":"List"}
{"op":"rows","sheet":"List","columns":[{"type":"string"},{"type":"number"}],"rows":[{"cells":[{"string":"Item"},{"string":"Amount"}]},{"cells":["a",1]},{"cells":["b",2]},{"cells":["c",3]}]}
{"op":"autoFilter","sheet":"List","range":"A1:B4"}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}
```

## addTable

Adds a table to a sheet: the header row, which the op writes, and the rows below it, which other ops write.

```text
{"op":"addTable","sheet":"Report","name":"Sales","at":"A1","columns":["Item","Amount"],"lastRow":20}
```

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `addTable` |
| `sheet` | string, required | The sheet |
| `name` | string, required | The name of the table, which formulas use (`Sales[Amount]`). The rules are those of a defined name of the workbook, and no table and no defined name of any scope has it, letter case aside |
| `at` | string, required | The top-left cell of the table, in its header row, such as `A1` |
| `columns` | array of strings, required | The names of the columns, from the left: one or more, each 1 to 255 UTF-16 code units with no control character (a line break is one), and no two the same, letter case aside |
| `lastRow` | integer | The last row of the table, at least the row below the header row. When left out, the table ends at the last row the sheet has when the workbook is saved, or at the row below the header row when the sheet has no later one |
| `tableStyle` | string or null | A table style built into Excel: `TableStyleLight1` to `TableStyleLight21`, `TableStyleMedium1` to `TableStyleMedium28` or `TableStyleDark1` to `TableStyleDark11`, spelled as here. `TableStyleMedium2` when left out; `"none"` gives the table no style, and `null` means the same |
| `filterButtons` | boolean | `false` leaves the filter buttons off the header cells. `true` when left out |

- **The op writes the header cells**, one text for each of `columns`. Excel repairs a workbook in which a header cell of a table does not hold the name of its column, so no other op writes them.
- **On a sheet the session added**, the rows are written from the top down, so send `addTable` before the rows of the table: the first row of a `rows` op after it is the row below the header. The header row follows the rules of `cell`: it is after what the sheet holds, or the op is `cell_behind_rows`. A later `cell` op for a header cell, also one that gives only a `style`, is `cell_behind_rows` too. The sheet counts toward the 8 sheets a session writes rows to.
- **On a sheet the workbook had**, the header cells keep their formats, and the op writes values: it asks Excel to calculate the workbook when it is opened, has the pivot tables whose data is on the sheet refreshed then, and makes a later `replaceRows` for the sheet `rows_edited`. The rows below the header row stay as they are. After the op, a `cell` that writes a value to a header cell, and a `merge` with `clearValues` that clears one, are `table_header` (the hint is the range of the header row); a `cell` that gives only a `style` is accepted.
- **The last row.** Leave `lastRow` out to write rows whose number is not known yet. The last row of the sheet is then, on a sheet the session added, the last row with a cell or a height (the `lastRow` of the sheet in the result's `sheets`), and, on a sheet the workbook had, the row that `appendRows` would write after (a row with only a format or a height counts), or the last row of the `appendRows` ops. It counts every row of the sheet, whatever its columns, so give `lastRow` when something else is below the table. A `lastRow` that is given is not extended by the rows written after the op, those of `appendRows` included.
- A table shares no cell with another table, a merged range or the filter of the sheet. This is checked when the workbook is saved, once every range is known. The range of an array formula, the cells a formula spills to and a pivot table are not checked: a table over one of them is written as it is, and Excel may ask to repair the workbook.
- A worksheet that keeps its `tableParts`, its `autoFilter`, its `mergeCells` or its `sheetData` inside an `mc:AlternateContent`, or has an `mc:AlternateContent` inside its `tableParts`, its `mergeCells` or its `sheetData` (around a `mergeCell`, for example), takes no table: the save fails with `xml_schema_invalid`.
- `deleteSheet` removes the tables the session added to the sheet, and their names can be used again. It does not change the formulas that name such a table (`Sales[Amount]`). The name of a table the workbook had stays taken when its sheet is deleted. A later `setDefinedName` with the name of the table is `defined_name_table`.
- An op holds at most 1,024 JSON values, so a table has at most 1,019 columns, or fewer when other keys are given. The tables a session adds are at most 1,024, and their columns at most 16,384 in all; those of a deleted sheet are not counted.
- Faults: `required`, `wrong_type` (a `lastRow` with a fraction or a negative one is not an integer of 0 or more), `unknown_key`, `not_cell_reference` (`/at`), `out_of_range` (`/at` in the last row of a sheet; `/columns` with no name, or with more than the columns from `at` to `XFD`; `/columns/0` for a name that is too long, is empty or has a character no header takes, with the hint `no control characters`; `/lastRow`), `column_name_taken` (the pointer is the later column, `/columns/1`, and the hint is the name of the earlier one), `unknown_value` (`/tableStyle`), `values_too_many`.
- Refusals when the op is applied: `sheet_missing`, `not_worksheet`, `relationships_unknown` (the relationships of the worksheet are not all known; the hint is its Relationships part), `rows_replaced`, `row_in_appended_rows`, `cell_behind_rows`, `sheets_with_rows_too_many`, `tables_too_many`, `table_columns_too_many`, `table_name_invalid` (the hint is the rule, as for `defined_name_invalid`), `table_name_taken` (the hint is the name of the table or the defined name that has it).
- Refusals when the workbook is saved, at the line of an op: `cell_in_formula` (a formula of the sheet owns a header cell), and, for each sheet the first of `table_overlap` (another table, at the later `addTable` op), `merge_table` (the range of a `merge` op, at that op), `table_merge` (a range the workbook had merged, at the `addTable` op) and `auto_filter_table` (the filter of an `autoFilter` op, at that op; the filter the sheet had, at the `addTable` op).

### Tables the workbook had

No op names a table the workbook had, but the ops that write the rows of its sheet change its range. The other ops leave it as it is.

**`appendRows`.** A table covers the rows added under it: its `ref`, and the range of its filter buttons, end at the last row that got a cell (one with only a `style` counts). The conditions of its filter are kept. It does so when all of this holds, and is left as it is when one does not; the op succeeds in both cases:

- The first row that got a cell is below the header row and no lower than the row right under the table. A table with no row of values yet, whose `ref` is its header and one empty row, takes the first row in that empty row. For a table with no header row, the first row is in its `ref` or right under it.
- The table has no totals row, and its data is the cells of the sheet, not a query or an XML map.
- A row has a cell in one of the columns of the table, and no array formula and no formula that spills is in one of them.
- The range it would have shares no cell with another table, a merged range or the filter of the sheet, those of the ops of the session included. So a note under the table that a `merge` op merges over its columns leaves the table as it is.
- The sheet and the part of the table keep what the above depends on where the engine reads it: not inside an `mc:AlternateContent`.
- Every other table part of the sheet gives a range: its `ref` is there and is a range.
- No other worksheet of the opened workbook has the part of the table too, one that a `deleteSheet` of the session deletes included. A workbook is not meant to have such a part, and the rows of one sheet would change the table of the other.

What a table does not follow: rows added further down, because the sheet has rows with only a format or a height under the table; a value a `cell` op writes right under it; and, for a table an `addTable` op added, the rows past the `lastRow` of the op. The filter of a sheet (`autoFilter`) follows no rows. The formulas of a calculated column are not written to the new rows: give them in the rows.

**`replaceRows`.** The rows replace the header cells too, so on a sheet that has a table with a header row the op is accepted only for a table that keeps its columns:

- The table is the only one of the sheet, one with no header row included, as is one whose part gives no range, and has one header row and no totals row. No other worksheet of the opened workbook has its part too, as for `appendRows`. Its data is the cells of the sheet, and its part gives one name of at most 255 UTF-16 code units for each column of its `ref`. Nothing the engine compares or moves is inside an `mc:AlternateContent`: the filter, the merged ranges and the rows of the sheet, and the filter, the sort and the columns of the table (the condition of one column may be: Excel keeps a filter by icon there). Otherwise the op is `table_header` when it is applied.
- In the row of the header, the cells in the columns of the table are strings that are the names of its columns, each once, in any order. They are compared as they are, letter case included. Otherwise the op is `table_header` when the workbook is saved. The cells beside the table are not compared. A column cannot be renamed, added or removed.
- No array formula and no formula that spills is in a column of the table, in any of the new rows, those above the header included: `table_array`.

The table then ends at the last row with a cell, and at least at the row below its header: it can shrink. A table whose header is in row 1048576 has no row below it, and the op is `table_header` when the workbook is saved. Its columns are in the order of the new header, and each keeps its `id`, its calculated column formula and its other settings by its name. The formula is carried as it is: one that names cells (`B2*C2`) and not columns (`[Qty]*[Price]`) names the same cells when the columns are in another order. The filter buttons are kept, and the conditions of the filter and the sort are removed, because the rows they hid or sorted are gone. The new range shares no cell with a merged range or the filter of the sheet. For those the workbook had, the refusal is `table_merge` or `auto_filter_table`; for those of the session it is `merge_table` at the `merge` op or `auto_filter_table` at the `autoFilter` op, with the new range as the hint. The header is checked first, then the array formulas, then the overlaps, and what is not at a `merge` or an `autoFilter` op is reported at the first `replaceRows` op of the sheet, with an empty pointer.

## autoFilter

Gives the sheet the filter buttons of a range, or removes the filter it has. A sheet has one filter: the filter of a later op replaces that of an earlier one and the one the sheet had.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `autoFilter` |
| `sheet` | string, required | The sheet |
| `range` | string or null, required | The range of the filter, from the row of the headers to the last row, such as `A1:D10`; `null` removes the filter and its defined name, and does nothing on a sheet that has neither |

- The op writes the `autoFilter` of the worksheet and the hidden defined name `_xlnm._FilterDatabase` of the sheet, in which Excel keeps the range too; `null` removes both. A later `renameSheet`, `moveSheet` or `deleteSheet` changes the name with the sheet. When a `setDefinedName` or `removeDefinedName` op changes the same name, the later op decides what the name is, and the filter of the worksheet stays as the `autoFilter` op wrote it.
- The conditions and the sort of the filter the sheet had are not kept. The rows a condition had hidden stay hidden, and the `filterMode` of the sheet's `sheetPr` stays as it is.
- The op writes no value: it can come before or after `replaceRows`, and it does not ask Excel to calculate the workbook when it is opened. The range is written as given: rows written below it do not extend it.
- Faults: `required` (hint `range`), `wrong_type` (the hint is `a string or null`), `not_range`, `single_cell_range`, `unknown_key`.
- Refusals: `sheet_missing`, `not_worksheet`, `sheet_name_invalid` (the pointer is `/sheet` and the hint `character`: the workbook gives the sheet a name that holds one of `[ ] : * ? / \`, which no formula can name; a `renameSheet` before the op gives it another, and `null` is accepted), `defined_name_table` (no pointer: a table of the workbook is named `_xlnm._FilterDatabase`, letter case aside, and the hint is its name; `null` is accepted), `defined_names_too_many` (no pointer: the workbook holds as many defined names as it can, and the sheet has no name for its filter yet), `auto_filter_table` (the range shares a cell with a table of the sheet, one it had or one an `addTable` op adds; the hint is the table's `ref`, the new one for a table whose rows `replaceRows` replaced). `auto_filter_table` is found when the workbook is saved, for the range of the last `autoFilter` op of the sheet, at the line of that op.
- A worksheet that keeps its `autoFilter`, or the `sortState` beside it, inside an `mc:AlternateContent` takes no `autoFilter` op: the save fails with `xml_schema_invalid`. `null` is accepted when the sheet has no `autoFilter`, in an `mc:AlternateContent` or outside one.
