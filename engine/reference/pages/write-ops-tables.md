---
title: Write ops for auto filters
summary: The write op that puts a filter on a range of a sheet - autoFilter.
tools: []
---

# Write ops for auto filters

Each of these ops names the sheet it writes to as `sheet`: one the session added with `addSheet`, or one the workbook had. A sheet that is not a worksheet (a chartsheet, a dialogsheet or a macro sheet) is `not_worksheet`.

This is a session that puts a filter on the rows it writes.

```ndjson
{"op":"create"}
{"op":"addSheet","name":"Report"}
{"op":"rows","sheet":"Report","columns":[{"type":"string"},{"type":"number"}],"rows":[{"cells":["Item",{"string":"Total"}]},{"cells":["a",1]},{"cells":["b",2]}]}
{"op":"autoFilter","sheet":"Report","range":"A1:B3"}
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
- The filter of a table is the table's own, and the op does not change it. A range that shares a cell with a table is `auto_filter_table`. It is found when the workbook is saved, at the line of the last `autoFilter` op of the sheet; the range of an earlier one is not checked.
- The op is accepted before and after `replaceRows`, and does not ask Excel to calculate the workbook when it is opened.
- Faults: `required` (hint `range`), `wrong_type` (the hint is `a string or null`), `not_range`, `single_cell_range`, `unknown_key`.
- An `autoFilter`, or the `sortState` of the sheet, that the worksheet has inside an `mc:AlternateContent` (markup that gives a choice of content to applications) cannot be replaced or removed: with a range and with `null`, the workbook is not written, and the diagnostic is `xml_schema_invalid` (`unexpected_element`, naming whichever of the two comes first inside one) at the worksheet part. `null` on a sheet that has no `autoFilter` changes nothing, also when it has such a `sortState`. The filter of a custom view is not the sheet's, and stays.
- Refusals: `sheet_missing`, `not_worksheet`, `auto_filter_table` (the hint is the table's `ref`), and three for the defined name, when `range` is not `null`:
  - `sheet_name_invalid` (the pointer is `/sheet` and the hint `character`): the workbook gives the sheet a name that holds one of `[ ] : * ? / \`, which Excel does not take and a formula cannot name. `renameSheet` gives the sheet another name.
  - `defined_name_table` (the pointer is empty and the hint is the table's name): a table of the workbook is named `_xlnm._FilterDatabase`.
  - `defined_names_too_many` (the pointer is empty).
