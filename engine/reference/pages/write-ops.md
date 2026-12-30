---
title: The ops of a write session
summary: The ops a write session reads as NDJSON to make or edit a workbook: a table of every op and the page that describes it, the session ops create, open and save, and an example session.
tools: []
---

# The ops of a write session

Read the page `guide-writing` (`xlsx-graft reference guide-writing`) before you write a workbook: it gives the steps and the checks before and after a write session.

A write session makes a workbook, or opens one and edits it, and writes the result. Its input is NDJSON: one JSON object on each line, each with an `op` that names it. The ops are applied in order. `xlsx-graft write` reads them from the standard input, and the C ABI and the Node.js addon run the same session.

The first op is `create` or `open`, the last is `save`, and none follows `save`. The first op that is not valid or that the workbook refuses ends the session, and no workbook is written. Each fault is an `op_invalid` or `op_refused` diagnostic with the `line` of the op and the `pointer` of the place in it; every reason is explained by `xlsx-graft reference diagnostics-write`.

An integer that a key of an op takes (a `position`, the `row` of `rowHeight`, `rows` and `columns` of `freezePanes`, a `spinCount`, a `theme`, an `indent`, a `textRotation`, a `rank` or a `stdDev` of `conditionalFormat`, a bound of a `whole` or `textLength` data validation) is written as a plain integer, without a decimal point or an exponent: `2` is read, and `2.0` and `2e0` are `wrong_type` although the JSON Schema accepts them as integers. The `row` of a row inside `rows`, `appendRows` or `replaceRows` also takes `2.0` and `2e0` (see `rows-json`).

A line is at most 1,048,576 bytes (the policy's `maxOpsLineBytes` changes that), not counting its line break, or the diagnostic is `too_large`. A line of only ASCII white space is skipped and still counts in the line numbers. An op holds at most 1,024 JSON values (each object, array, string, number, boolean and `null`; the keys and the line's own object are not counted), or, for `rows`, `appendRows` and `replaceRows`, at most 1,024 outside their `rows` and `columns`; a line with more is `values_too_many`. A caller with many rows splits them over several ops.

An op that names a sheet gives its name as `sheet`. The name is compared as the workbook writes it, letter case aside; a name that is no sheet is `sheet_missing`.

**Where each op is described.** `Session` says which part of a workbook the op writes, not which kind of session may use it: `create` is what this session made (the workbook of a session that starts with `create`, where `create` is that first line, or a sheet that `addSheet` added, in a session of either kind), `open` is what the opened workbook had (a sheet of the input workbook, in a session that starts with `open`, where `open` is that first line), and `either` is both. `Page` names the pages that describe the op; the op's section is in the first one. A page is read with `xlsx-graft reference <page>`.

| Op | Session | Page |
| --- | --- | --- |
| `create` | create | `write-ops` |
| `open` | open | `write-ops` |
| `save` | either | `write-ops` |
| `addSheet` | either | `write-ops-workbook` |
| `renameSheet` | either | `write-ops-workbook` |
| `deleteSheet` | either | `write-ops-workbook` |
| `moveSheet` | either | `write-ops-workbook` |
| `setSheetState` | either | `write-ops-workbook` |
| `activateSheet` | either | `write-ops-workbook` |
| `setDefinedName` | either | `write-ops-workbook` |
| `removeDefinedName` | either | `write-ops-workbook` |
| `style` | either | `write-ops-workbook` |
| `rows` | create | `write-ops-content`, `rows-json` |
| `appendRows` | open | `write-ops-content`, `rows-json` |
| `replaceRows` | open | `write-ops-content`, `rows-json` |
| `cell` | either | `write-ops-content`, `rows-json` |
| `merge` | either | `write-ops-content` |
| `unmerge` | open | `write-ops-content` |
| `columnWidth` | either | `write-ops-content` |
| `rowHeight` | open | `write-ops-content` |
| `freezePanes` | either | `write-ops-content` |
| `protectSheet` | either | `write-ops-content` |
| `unprotectSheet` | open | `write-ops-content` |
| `dataValidation` | either | `write-ops-cell-rules` |
| `conditionalFormat` | either | `write-ops-cell-rules` |
| `removeDataValidation` | open | `write-ops-cell-rules` |
| `removeConditionalFormat` | open | `write-ops-cell-rules` |

The ops as a JSON Schema are the page `write-ops-schema`: `xlsx-graft reference write-ops-schema` prints the Schema, and one line of ops validates against its top level.

**A session of four ops.** It creates a workbook, adds a sheet, writes two rows and saves with the dates of the workbook (the engine reads no clock).

```ndjson
{"op":"create"}
{"op":"addSheet","name":"Sheet1"}
{"op":"rows","sheet":"Sheet1","columns":[{"type":"string"},{"type":"number"}],"rows":[{"cells":["a",1]},{"cells":["b",2]}]}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}
```

**How the pages are kept.** An op that has been described on a page is never moved to another page. A later group of ops gets a page of its own, named `write-ops-<noun>`. A name that ends with `-schema` is a JSON Schema page and nothing else. `write-ops-content` holds the ops that write the content of the one sheet that `sheet` names (values, merged cells, widths and heights, frozen panes, protection). `write-ops-cell-rules` holds the ops that add or remove the data validations and the conditional format rules of a range of one sheet.

## create

Makes a new workbook from the engine's built-in blank one, and takes no input workbook. The workbook has no sheet until its first `addSheet`: a `renameSheet`, `deleteSheet`, `moveSheet`, `setSheetState`, `activateSheet`, `setDefinedName`, `removeDefinedName` or `save` before it is `no_sheet_added` (the hint is `addSheet`). A `style` is allowed there.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `create` |
| `default` | object | What the built-in workbook starts with: `font` and `rowHeight`, below |
| `rules` | object | The rules of the check the workbook is verified under before it is kept: `targets` and `bestEffort` (arrays of strings), `functions` and `parts` (each an object with an `allow` array of strings), and `failOn` (`error` or `warn`). Every key may be left out |

- `default.font` is an object with `name` (a string of one or more characters XML 1.0 can hold) and `size` (a number from 1 to 409), both required. It is the font of cell format 0.
- `default.rowHeight` is a number from 0 to 409, the height in points of the rows of the worksheets.
- Faults: `unknown_key`, `wrong_type`, `required` (the hint is the key, `name` or `size`), `out_of_range` (the pointer is `/default/font/name`, `/default/font/size` or `/default/rowHeight`; the hint is the range), `input_given` (an input workbook was given to a session that creates one).
- A fault of `rules` is a `rules_invalid` or `target_invalid` diagnostic, not `op_invalid`, with the pointer `/rules`.

## open

Edits the input workbook the session is given. A session without an input workbook, or with an empty path or empty data for one, is `input_missing`.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `open` |
| `rules` | object | As for `create` |

- Faults: `unknown_key`, `wrong_type`, `input_missing`, and `rules_invalid` or `target_invalid` for `rules`.
- A finding the input workbook already had is reported in `carriedDiagnostics` and does not fail the save, unless the input has more findings as strong as `failOn` than the policy's `maxDiagnostics`.

## save

Writes the workbook, after verifying it under the rules of the first op. When a finding the session introduced is as strong as `failOn`, no workbook is written.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `save` |
| `properties` | object | The dates of the workbook: `created` and `modified` |

- `properties.created` and `properties.modified` are strings of the form `YYYY-MM-DDThh:mm:ssZ` (UTC, to the second). The engine reads no clock, so a workbook has a date only when `save` gives it.
- For a created workbook, when only one of the two is given the other is the same date. For an opened workbook only `modified` may be given, and its `created` date is kept: `created` is `created_on_open` (the pointer is `/properties/created`).
- Faults: `unknown_key`, `wrong_type`, `not_date` (the hint is `YYYY-MM-DDThh:mm:ssZ`), `created_on_open`, `no_sheet_added` (a created workbook that has no sheet), and the refusals `core_properties_external` and `relationships_unknown` (the package has no part the dates can be written to).
- A session that ends without `save` is `missing_save`, and an op after `save` is `line_after_save`.
