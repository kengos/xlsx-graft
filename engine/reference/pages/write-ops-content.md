---
title: Write ops for the content of a sheet
summary: The write ops that write the content of the one sheet their `sheet` names - rows, appendRows, replaceRows, cell, merge, unmerge, columnWidth, rowHeight, freezePanes, protectSheet and unprotectSheet.
tools: []
---

# Write ops for the content of a sheet

Each of these ops names the sheet it writes to as `sheet`. A sheet is one the session added with `addSheet`, or one the workbook had (an opened workbook's). The table of `write-ops` says, for each op, which of the two it applies to; an op for the other kind is refused with a reason that names the op: `rows_on_existing_sheet`, `rows_on_added_sheet`, `unmerge_on_added_sheet`, `row_height_on_added_sheet`, `unprotect_on_added_sheet`, `clear_on_added_sheet`, `width_reset_on_added_sheet` or `format_replace_on_added_sheet`. A sheet that is not a worksheet (a chartsheet, a dialogsheet or a macro sheet) is `not_worksheet`.

A sheet the session added gets its rows and cells from the top down: each row is written when it is given, so a row must be after the last one written. A session writes rows to at most 8 sheets (`sheets_with_rows_too_many`, `args.max` 8). A sheet the session added counts once a `rows` op writes a row to it, or a `cell` or `addTable` op writes a cell to it. A sheet the workbook had counts once an `appendRows` or `replaceRows` op writes a row to it; a `cell` or `addTable` op does not make it count.

This is a session that writes the content of a sheet it added. The ops need `create` first, as every example session does.

```ndjson
{"op":"create"}
{"op":"style","name":"Head","font":{"bold":true}}
{"op":"addSheet","name":"Report"}
{"op":"rows","sheet":"Report","columns":[{"type":"string"},{"type":"number"}],"rows":[{"cells":[{"string":"Item","style":"Head"},{"string":"Total","style":"Head"}]},{"cells":["a",1]},{"cells":["b",2]}]}
{"op":"cell","sheet":"Report","at":"A4","string":"Sum"}
{"op":"cell","sheet":"Report","at":"B4","number":3}
{"op":"merge","sheet":"Report","range":"D1:E1"}
{"op":"columnWidth","sheet":"Report","columns":"A:B","width":20}
{"op":"freezePanes","sheet":"Report","rows":1}
{"op":"protectSheet","sheet":"Report","allow":{"formatCells":true}}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}
```

## rows

Writes rows to a sheet the session added. The way a cell is written (its column's type, the tags such as `string`, `date` and `formula`, the cell formats) is in the page `rows-json`: `xlsx-graft reference rows-json`.

```text
{"op":"rows","sheet":"Report","columns":[{"type":"date"},{"type":"number"},{}],"rows":[{"row":2,"cells":["2024-01-01",12.5,"a"]}]}
```

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `rows` |
| `sheet` | string, required | The sheet the session added |
| `columns` | array | Up to 16,384 objects `{"type"?, "style"?}`; the element `i` declares column `i + 1` |
| `rows` | array, required | Row objects `{"row"?, "height"?, "cells"}` |

- A row that leaves out `row` is the row after the row before it; the first row of the op is the row after the last row the sheet was given (row 1 for a sheet with none). A row that gives its `row` and is not after the last one is the refusal `row_out_of_order`, with `args.row` and `args.lastRow`.
- A `rows` op is read one row at a time, so the faults come in the order of the document, and the rows before the fault were written when it is found; the session fails and no workbook is written.
- Faults of the batch (`op_invalid`): `required`, `unknown_key`, `wrong_type`, `out_of_range`, `unknown_value` (a column type), `style_undeclared`, `tags_too_many`, `value_text_invalid`, `inexact_integer`, the `formula_*` reasons and `array_not_at_cell`. Each is explained by `xlsx-graft reference diagnostics-write`.
- Refusals: `rows_on_existing_sheet`, `row_out_of_order`, `date_out_of_range`, `sheets_with_rows_too_many`. A string longer than 32,767 UTF-16 code units is cut and reported as `cell_truncated`.

## appendRows

Writes rows after the last row of a sheet the workbook had. The keys and the rows are those of `rows` (see `rows-json`).

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `appendRows` |
| `sheet` | string, required | A sheet the workbook had |
| `columns` | array | As for `rows` |
| `rows` | array, required | As for `rows` |

- The first row that leaves out `row` follows the last row of the sheet: the greatest of the last row of the sheet's part and of what the earlier ops of the session wrote there (a `cell`, a `rowHeight`, an `addTable`, a `merge` with `clearValues`, an earlier `appendRows`). A `row` that is not after the last row is `row_out_of_order`.
- After the rows are written, a `cell`, a `rowHeight`, an `addTable` or a `merge` with `clearValues` for a row that is not above the first row `appendRows` wrote is `row_in_appended_rows` (`args.row`, `args.firstRow`); a row above it can still be written.
- A table the workbook had whose last row is right above the rows follows them: when the workbook is saved, its range (`ref`), with that of its filter buttons, ends at the last appended row that has a cell. The rows are counted by their cells, one that gives only a `style` included; a row with only a height does not count. A table follows when all of these hold:
  - The first appended row is below its header (at its first row or below, for a table with no header), and no lower than the row right below its range. An empty table, whose range is the header and one empty row, takes its first row there.
  - It has no totals row, its rows do not come from a query or an XML map, its part is of the form of the schema, with no more header rows than rows, and no other relationship of the package targets its part.
  - One of its columns has a cell in the appended rows, and none is in the range of an array formula or in the column of a formula that spills there.
  - The longer range shares no cell with another table, a merged range or the auto filter of the sheet, those of the other ops of the session included, and no two tables of the sheet share one already.
- A table that does not follow keeps its range, and the op is not refused for it: a note below a table can be appended and merged. The result does not say which tables followed. A table does not follow rows that are lower because the sheet has rows of cell formats alone below the table, nor a value a `cell` op writes right below it. The auto filter of the sheet does not follow. The conditions of the filter of a table that follows stay, and hide none of the appended rows until the filter is applied again in Excel.
- Any value written to a sheet the workbook had asks Excel to calculate the workbook when it is opened.
- Refusals: `rows_on_added_sheet` (the sheet was added by the session; use `rows`), `rows_replaced` (a `replaceRows` op replaced the sheet's rows), `row_out_of_order`, `date_out_of_range`, `sheets_with_rows_too_many`, `not_worksheet`. The batch's own faults are those of `rows`.

## replaceRows

Writes rows in place of the rows of a sheet the workbook had.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `replaceRows` |
| `sheet` | string, required | A sheet the workbook had |
| `columns` | array | As for `rows` |
| `rows` | array, required | As for `rows` |

- The first row of the first `replaceRows` op that leaves out `row` is row 1, and the rows of a later `replaceRows` op follow the last row of the one before it.
- After it, `cell`, `rowHeight`, `appendRows`, `addTable` and `merge` with `clearValues` for the sheet are `rows_replaced`. `merge`, `unmerge`, `columnWidth`, `freezePanes`, `autoFilter`, `protectSheet` and `unprotectSheet` are accepted.
- A sheet with one table that has one header row takes rows that hold that header: in the row and the columns of the table's header, the names of all its columns, each once, in any order, as strings that are the same character for character. The other cells of the row, and the rows above it, hold what the rows give.
  - The table then ends at the last new row that has a cell (one that gives only a `style` included), and no higher than the row below its header, so it can also get shorter. Its columns are put in the order of the header, each with its `id` and its formula.
  - The conditions and the sort of its filter are removed, and the filter buttons stay; a button that was hidden for one column is shown again.
  - A column cannot be renamed, added or removed: the rows are `table_header`.
  - The new range shares no cell with a merged range or the auto filter of the sheet, and no range of an array formula of the rows is in one of its columns (`table_array`). These are found when the workbook is saved. The new range is not compared with the pivot tables of the sheet.
- A table with no header row does not change, unless the sheet also has one with a header row, which is `table_header`.
- Refusals: `rows_on_added_sheet`, `rows_edited` (an earlier `cell`, `rowHeight`, `appendRows`, `addTable` or `merge` with `clearValues` changed the sheet's rows), `table_header` (the sheet has a table with a header row that cannot take the rows: it has a totals row, more than one header row or rows from a query or an XML map, or its part is not of the form of the schema, another relationship of the package targets its part, the sheet has another table, or the rows do not hold its header; the hint is the table's `ref`), `row_out_of_order`, `date_out_of_range`, `sheets_with_rows_too_many`, `not_worksheet`; and, when the workbook is saved, `table_array`, `table_merge`, `merge_table` and `auto_filter_table`.

## cell

Writes one cell. Its value and `style` are written as a tagged cell of a row is (see `rows-json`).

```text
{"op":"cell","sheet":"Report","at":"B4","number":5,"style":"Head"}
```

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `cell` |
| `sheet` | string, required | The sheet |
| `at` | string, required | The cell reference, such as `B3` |
| `replaceFormat` | boolean | `true` gives the cell the format of `style` alone, in place of its own. It needs a `style`. A sheet the session added has no format to replace. `false` when left out |
| `style` | string | The name of a style an earlier `style` op declared |
| `value` | string, number, boolean or null | A value read as the cell's column type would read it; `null` empties the cell |
| `string` | string | A text, as it is |
| `number` | number | A number |
| `bool` | boolean | A boolean |
| `date` | string | `YYYY-MM-DD` |
| `time` | string | `hh:mm`, `hh:mm:ss` or `hh:mm:ss.s...` |
| `datetime` | string | `YYYY-MM-DDThh:mm`, with `:ss` and `.s...` optional |
| `duration` | string | An elapsed time, `h...:mm`, `h...:mm:ss` or `h...:mm:ss.s...` |
| `error` | string | An error value, such as `#N/A` |
| `formula` | string | A formula, written without the `=` |
| `result` | string, number or boolean | The value the formula was last calculated to. Only with `formula` |
| `array` | string | The range of an array formula, whose top-left cell is `at`. Only with `formula` |

- At most one of the tags `value`, `string`, `number`, `bool`, `date`, `time`, `datetime`, `duration`, `error` and `formula` is given (`tags_too_many`). A `cell` with no tag and no `style` is `required` (the hint is `value`). On a sheet the session added, a `cell` with `{"value": null}` and no `style` is also `required` (the hint is `value`), since the sheet has no cell to empty. A `cell` with a `style` and no tag changes the cell's format and nothing else; the style is laid over the cell's own format.
- On a sheet the session added, the cell must be after what the sheet holds: in a row after the last row written or, in the row a `cell` op opened, in a column after the last cell's. Otherwise it is `cell_behind_rows` (`args.lastRow`, and `args.lastColumn` in the open row). A `rows` op closes the open row.
- On a sheet the workbook had, a value keeps the cell's format and discards its formula and cached value, and asks Excel to calculate the workbook when it is opened.
- Faults: `not_cell_reference` (the pointer is `/at`), `required`, `wrong_type`, `unknown_key`, `style_undeclared` (the pointer is `/style`), `value_text_invalid`, `inexact_integer`, the `formula_*` reasons, `array_not_at_cell`.
- Refusals: `cell_behind_rows`, `format_replace_on_added_sheet`, `cell_in_formula` (a formula of the sheet owns the cell), `table_header` (a header cell of a table, also of one an `addTable` op added), `row_in_appended_rows`, `rows_replaced`, `date_out_of_range`, `sheets_with_rows_too_many` (only on a sheet the session added), `style_items_too_many`, `not_worksheet`.

## merge

Merges a range of cells.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `merge` |
| `sheet` | string, required | The sheet |
| `range` | string, required | A range of more than one cell, such as `A1:B2` |
| `clearValues` | boolean | `true` clears the values of the range's cells other than its top-left one. A sheet the session added holds none to clear. `false` when left out |

- Faults: `not_range`, `single_cell_range` (the range covers one cell), `required`, `wrong_type`, `unknown_key`.
- Refusals: `clear_on_added_sheet`, `merge_overlap` (the hint is a range it overlaps), `merge_table` (a table of the sheet, or one an `addTable` op adds, holds part of the range), `merges_too_many` (`args.max` 262144, counted over the whole session), `table_header` (with `clearValues`, a header cell of a table an `addTable` op added), `cell_in_formula`, `row_in_appended_rows`, `rows_replaced`, `not_worksheet`.

## unmerge

Removes the merge of a range of a sheet the workbook had.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `unmerge` |
| `sheet` | string, required | A sheet the workbook had |
| `range` | string, required | The merged range, with the corners it was merged with |

- Faults: `not_range`, `single_cell_range`, `required`, `wrong_type`, `unknown_key`.
- Refusals: `unmerge_on_added_sheet`, `merge_missing` (the range is not one the sheet merges), `not_worksheet`.

## columnWidth

Gives columns a width, or removes the width they have.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `columnWidth` |
| `sheet` | string, required | The sheet |
| `columns` | string, required | A column or a range of columns, such as `B` or `B:D` |
| `width` | number or null, required | The width in characters, from 0 to 255; `null` removes the width the columns have, which a sheet the session added does not have |

- A later op replaces the width of a column an earlier one gave.
- Faults: `not_columns`, `required` (hint `width`), `wrong_type` (the hint is `a number or null`), `out_of_range` (`0 to 255`), `unknown_key`.
- Refusals: `width_reset_on_added_sheet`, `column_widths_too_many` (`args.max` 65536, counted over the whole session), `not_worksheet`.

## rowHeight

Gives a row of a sheet the workbook had a height, or removes the height it has. A row of a sheet the session added takes its height from the `height` of the row in `rows`.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `rowHeight` |
| `sheet` | string, required | A sheet the workbook had |
| `row` | integer, required | The row, from 1 to 1048576 |
| `height` | number or null, required | The height in points, from 0 to 409; `null` removes the height |

- Faults: `required`, `wrong_type`, `out_of_range` (`1 to 1048576` for `row`, `0 to 409` for `height`), `unknown_key`.
- Refusals: `row_height_on_added_sheet` (the hint is `height`), `row_heights_too_many` (`args.max` 65536), `row_in_appended_rows`, `rows_replaced`, `not_worksheet`.

## freezePanes

Freezes the first rows and columns of a sheet. The panes of a later op replace those of an earlier one; 0 rows and 0 columns freeze nothing.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `freezePanes` |
| `sheet` | string, required | The sheet |
| `rows` | integer | How many rows to freeze, from 0 to 1048575. 0 when left out |
| `columns` | integer | How many columns to freeze, from 0 to 16383. 0 when left out |

- Faults: `wrong_type`, `out_of_range` (the hint is the range), `required`, `unknown_key`. Refusal: `not_worksheet`.

## protectSheet

Protects a sheet. The protection of a later op replaces that of an earlier one.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `protectSheet` |
| `sheet` | string, required | The sheet |
| `password` | string | The password, 1 to 255 UTF-16 code units. The workbook stores its hash. No password protects the sheet without one |
| `salt` | string | The salt of the hash: 16 bytes in base64 with the padding `==`. When left out, the host gives 16 random bytes. Only with `password` |
| `spinCount` | integer | The spin count of the hash, from 1 to 10000000. 100000 when left out. Only with `password` |
| `allow` | object | What the protected sheet allows, each a boolean: `selectLockedCells` and `selectUnlockedCells` (true when left out), and `formatCells`, `formatColumns`, `formatRows`, `insertColumns`, `insertRows`, `insertHyperlinks`, `deleteColumns`, `deleteRows`, `sort`, `autoFilter`, `pivotTables`, `editObjects` and `editScenarios` (false when left out) |

- Faults: `required` (hint `password`, when `salt` or `spinCount` is given alone), `not_salt` (the hint is `16 bytes in base64`), `out_of_range` (`1 to 255 UTF-16 code units` for `password`, `1 to 10000000` for `spinCount`), `wrong_type`, `unknown_key` (also inside `allow`).
- Refusal: `not_worksheet`.

## unprotectSheet

Removes the protection of a sheet the workbook had.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `unprotectSheet` |
| `sheet` | string, required | A sheet the workbook had |

- Faults: `required`, `wrong_type`, `unknown_key`. Refusals: `unprotect_on_added_sheet`, `not_worksheet`.
