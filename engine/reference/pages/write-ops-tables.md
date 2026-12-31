---
title: Write ops for auto filters and tables
summary: The write ops that put a filter on a range of a sheet and add tables - autoFilter and addTable.
tools: []
---

# Write ops for auto filters and tables

Each of these ops names the sheet it writes to as `sheet`: one the session added with `addSheet`, or one the workbook had. A sheet that is not a worksheet (a chartsheet, a dialogsheet or a macro sheet) is `not_worksheet`.

The range of a table the workbook had follows the rows `appendRows` writes right below it; `write-ops-content` says when. It is that of the new rows after `replaceRows`, when they hold the header of the table. The range of a table an `addTable` op adds is the one its section below says.

This is a session that puts a filter on the rows it writes to one sheet, and makes a table of the rows it writes to another.

```ndjson
{"op":"create"}
{"op":"addSheet","name":"Report"}
{"op":"rows","sheet":"Report","columns":[{"type":"string"},{"type":"number"}],"rows":[{"cells":["Item",{"string":"Total"}]},{"cells":["a",1]},{"cells":["b",2]}]}
{"op":"autoFilter","sheet":"Report","range":"A1:B3"}
{"op":"addSheet","name":"Data"}
{"op":"addTable","sheet":"Data","name":"Sales","at":"A1","columns":["Item","Amount"]}
{"op":"rows","sheet":"Data","rows":[{"cells":["a",1]},{"cells":["b",2]}]}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}
```

## autoFilter

Puts the filter buttons of Excel on the first row of a range, or removes the filter of the sheet. A sheet has one filter: a later op replaces the filter of an earlier one, and the filter the workbook had.

```text
{"op":"autoFilter","sheet":"Report","range":"A1:D10"}
{"op":"autoFilter","sheet":"Report","range":null}
```

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `autoFilter` |
| `sheet` | string, required | The sheet |
| `range` | string or null, required | A range of more than one cell, from the header row to the last row, such as `A1:D10`; `null` removes the filter, and changes nothing on a sheet that has none |

- The op sets no filter condition. The conditions and the sort of the filter the workbook had are not kept, also when `range` is the range it had. The rows those conditions hid stay hidden, and so does the mark of the sheet that its rows are filtered (`filterMode` of `sheetPr`).
- Excel keeps the range in a hidden defined name of the sheet too, `_xlnm._FilterDatabase`. The op sets that name, or removes it for `null`, when the op is applied: a later `renameSheet`, `moveSheet` or `deleteSheet` changes it as it changes every defined name, and a later `setDefinedName` or `removeDefinedName` for that name wins over the op.
- The range does not grow: rows written below it later are not part of the filter.
- The filter of a table is the table's own, and the op does not change it. A range that shares a cell with a table, one the workbook had or one an `addTable` op adds, is `auto_filter_table` (a table that takes the rows of `replaceRows` is compared with the range it has after them). It is found when the workbook is saved, at the line of the last `autoFilter` op of the sheet; the range of an earlier one is not checked.
- The op is accepted before and after `replaceRows`, and does not ask Excel to calculate the workbook when it is opened.
- Faults: `required` (hint `range`), `wrong_type` (the hint is `a string or null`), `not_range`, `single_cell_range`, `unknown_key`.
- An `autoFilter`, or the `sortState` of the sheet, that the worksheet has inside an `mc:AlternateContent` (markup that gives a choice of content to applications) cannot be replaced or removed: with a range and with `null`, the workbook is not written, and the diagnostic is `xml_schema_invalid` (`unexpected_element`, naming whichever of the two comes first inside one) at the worksheet part. `null` on a sheet that has no `autoFilter` changes nothing, also when it has such a `sortState`. The filter of a custom view is not the sheet's, and stays.
- Refusals: `sheet_missing`, `not_worksheet`, `auto_filter_table` (the hint is the range of the table), and three for the defined name, when `range` is not `null`:
  - `sheet_name_invalid` (the pointer is `/sheet` and the hint `character`): the workbook gives the sheet a name that holds one of `[ ] : * ? / \`, which Excel does not take and a formula cannot name. `renameSheet` gives the sheet another name.
  - `defined_name_table` (the pointer is empty and the hint is the table's name): a table of the workbook is named `_xlnm._FilterDatabase`.
  - `defined_names_too_many` (the pointer is empty).

## addTable

Adds a table to a sheet. The op writes the names of the columns to the header cells, from `at` to the right, and the rows below them are written with the other ops.

```text
{"op":"addTable","sheet":"Data","name":"Sales","at":"A1","columns":["Item","Amount"]}
{"op":"addTable","sheet":"Data","name":"Costs","at":"D1","columns":["Item"],"lastRow":9,"tableStyle":null,"filterButtons":false}
```

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `addTable` |
| `sheet` | string, required | The sheet |
| `name` | string, required | The name formulas call the table by (`Sales[Amount]`). It follows the rules of a defined name, and no other table and no defined name of the workbook, of any scope, has it, letter case aside |
| `at` | string, required | The cell of the header of the first column, such as `A1` |
| `columns` | array of strings, required | The names of the columns, from the left: at least one, each of 1 to 255 UTF-16 code units with no control character (a line break is one), and no two the same, letter case aside |
| `lastRow` | integer | The last row of the table, after its header row, up to 1048576. When left out, the last row the sheet has when the workbook is saved |
| `tableStyle` | string or null | A table style built into Excel, spelled as Excel names it: `TableStyleLight1` to `TableStyleLight21`, `TableStyleMedium1` to `TableStyleMedium28` or `TableStyleDark1` to `TableStyleDark11`. `TableStyleMedium2` when left out; `null` for no style |
| `filterButtons` | boolean | Whether the header cells show the buttons of a filter. `true` when left out |

- An op holds at most 1,024 values, so a table has at most about 1,019 columns (`values_too_many`).
- **On a sheet the session added**, send the op before the rows of the table: the header cells are written as `cell` ops write them, so they must be after what the sheet holds (`cell_behind_rows`), and the rows of a `rows` op follow them. A later `cell` op on a header cell, also one that gives only a `style`, is `cell_behind_rows` too.
- **On a sheet the workbook had**, the header cells get the names as their values and keep their formats. As for any value written to such a sheet, Excel is asked to calculate the workbook when it is opened, and a later `replaceRows` is `rows_edited`. A later `cell` op that writes a value to a header cell of the table, or a later `merge` with `clearValues` that would clear one, is `table_header` (the hint is the range of the header); a `cell` op that gives only a `style` is accepted.
- A table with a `lastRow` ends there, whatever a later op writes; give it when other cells are below the table. A table without it ends at the last row of the sheet when the workbook is saved, and never above the row after its header. On a sheet the session added, that is the `lastRow` of the sheet in the result (a row with a height and no cell counts, a row with neither does not). On a sheet the workbook had, it is the row `appendRows` writes after (rows with only cell formats count), with the rows appended.
- `deleteSheet` deletes the tables added to the sheet, and their names can be used again. The names of the tables that a sheet of the workbook had cannot. A formula that names a table of the deleted sheet (`Sales[Amount]`) stays as it is.
- The range of a table shares no cell with another table, with a merged range or with the auto filter of the sheet. The ranges are compared when the workbook is saved, in this order, and the first overlap is reported: `table_overlap` at the `addTable` op, of two added at the later one; `merge_table` at the `merge` op, or `table_merge` at the `addTable` op for a range the workbook had merged; `auto_filter_table` at the `autoFilter` op, or at the `addTable` op for the filter the workbook had.
- The range is not compared with the ranges of the array formulas and of the formulas that spill, nor with the pivot tables of the sheet. Excel repairs a workbook that has an array formula of more than one cell in a table.
- Faults: `required`, `wrong_type` (the hint is `an array` for `/columns`, `a string` for `/columns/0`, `a string or null` for `/tableStyle`), `unknown_key`, `not_cell_reference` (the pointer is `/at`), `out_of_range` (`/at` in the last row of a sheet, `/columns` with no name or past the column `XFD`, `/columns/0` with the hint `1 to 255 UTF-16 code units` or `no control characters`, and `/lastRow`), `column_name_taken` (the pointer is the later name, such as `/columns/1`, and the hint the earlier one), `unknown_value` (`/tableStyle`).
- Refusals: `sheet_missing`, `not_worksheet`, `table_name_invalid` (the hint is the first rule the name breaks, as for `defined_name_invalid`), `table_name_taken` (the hint is the name of the table or the defined name), `table_overlap`, `table_merge`, `merge_table`, `auto_filter_table`, `tables_too_many` (`args.max` 1024, counted over the whole session), `table_columns_too_many` (`args.max` 16384, the columns of all the tables the session adds), and those of a value in the header cells: `cell_behind_rows` and `sheets_with_rows_too_many` on a sheet the session added, and `row_in_appended_rows`, `rows_replaced`, `cell_in_formula` and `relationships_unknown` (the relationships of the sheet cannot all be read, so none can be added; the hint is its Relationships part) on a sheet the workbook had. A later `setDefinedName` with the name of the table is `defined_name_table`.
- A `tableParts` that the worksheet has inside an `mc:AlternateContent` cannot be added to: the workbook is not written, and the diagnostic is `xml_schema_invalid` (`unexpected_element`) at the worksheet part.
