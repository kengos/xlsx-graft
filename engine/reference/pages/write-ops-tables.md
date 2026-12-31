---
title: Write ops for tables and filters
summary: The write op autoFilter, which gives the sheet its `sheet` names the filter buttons of a range, or removes them.
tools: []
---

# Write ops for tables and filters

The op of this page names the sheet it writes to as `sheet`: one the session added with `addSheet`, or one the workbook had (an opened workbook's). A sheet that is not a worksheet (a chartsheet, a dialogsheet or a macro sheet) is `not_worksheet`.

This is a session that writes four rows to a sheet and gives the range the filter buttons.

```ndjson
{"op":"create"}
{"op":"addSheet","name":"Report"}
{"op":"rows","sheet":"Report","columns":[{"type":"string"},{"type":"number"}],"rows":[{"cells":[{"string":"Item"},{"string":"Amount"}]},{"cells":["a",1]},{"cells":["b",2]},{"cells":["c",3]}]}
{"op":"autoFilter","sheet":"Report","range":"A1:B4"}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}
```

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
- Refusals: `not_worksheet`, `defined_names_too_many` (no pointer: the workbook holds as many defined names as it can, and the sheet has no name for its filter yet), `auto_filter_table` (the range shares a cell with a table of the sheet; the hint is the table's `ref`). `auto_filter_table` is found when the workbook is saved, for the range of the last `autoFilter` op of the sheet, at the line of that op.
