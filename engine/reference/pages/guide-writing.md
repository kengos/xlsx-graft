---
title: Writing a workbook
summary: The steps to write or change a workbook with the xlsx-graft CLI, which the MCP server has no tool for, and the checks before and after.
tools: []
---

# Writing a workbook

The MCP server has no tool that writes a workbook. Write a workbook with the command `xlsx-graft write` of the xlsx-graft CLI.

## Before you write

1. Check that you have a shell and the `xlsx-graft` command. When the shell or the `xlsx-graft` command is missing, do not write the workbook: tell the user. Do not write the workbook with another library without telling the user.
2. Run `xlsx-graft --version` and call the MCP tool `version`. When the two versions differ, read the op pages of step 3 with `xlsx-graft reference <page>`, because the CLI and the MCP server each hold the pages of their own version.
3. Read the pages of the ops: `write-ops`, `write-ops-workbook`, `write-ops-content` and `rows-json`. The page `write-ops-schema` is for a program that validates ops.
4. Call `sheets` (CLI: `xlsx-graft sheets FILE`) for the names of the sheets. A sheet with `nameTidied` in the result of the tool has a `name` that is not the workbook's own: do not write that `name` in an op. Take the exact name of the same `index` from the CLI, without retyping it: `xlsx-graft sheets FILE --format json | jq -ac '.sheets[N].name'`, with N the `index`.
5. Before a `setDefinedName` or `removeDefinedName` op, list the defined names with the CLI: `xlsx-graft defined-names FILE --format json`. Take the exact `name` and `scope` of the definition from that list, without retyping them: `jq -ac '.definedNames[N].name'`, with N the position of the definition in the list, from 0. A `setDefinedName` op whose name or scope matches no definition adds a new definition, so a name that only looks like an existing one leaves the existing one unchanged. No op can choose a definition whose `scope` is `null` and whose `sheetIndex` is a number, because there is no sheet name to write: an op without `scope` chooses a name of the whole workbook. The ops do not match some other listed names (the section "Names a write op does not match" of the page `defined-names`): after you write, list the names again and check that no name is twice in one scope. When `truncated` is `true`, a name that is not in the list may still be in the workbook: ask the user before you write it.
6. Check which rows and cells the ops write. When a sheet may have a row of totals, ask the user before you write.
   - `describe_sheet` (CLI: `xlsx-graft describe-sheet`) returns no formulas.
   - `appendRows` writes after the last row of the sheet, also when that row is a row of totals or holds no value.
   - No op inserts a row.
   - `appendRows` and `cell` do not extend the range of a table, or the range that a formula such as `SUM` refers to.
7. Check what a `cell` op replaces. On a sheet of an opened workbook, a `cell` op that writes a value keeps the cell's format, discards the cell's formula and cached value, and asks Excel to calculate the workbook when Excel opens it. The op is refused (`cell_in_formula`) when a formula of the sheet owns the cell.

## Write to a new path

Give `--output` a path that is not the path of the original workbook. The command writes the file at `--output` only when the result's `ok` is `true`.

```sh
xlsx-graft write /abs/in.xlsx --output /abs/out.xlsx --format json < ops.ndjson
```

The file `ops.ndjson` holds one op on each line. The example session opens a workbook, appends two rows to the sheet `Sheet1` and saves the workbook with a modified date.

```ndjson
{"op":"open"}
{"op":"appendRows","sheet":"Sheet1","rows":[{"cells":["East",120]},{"cells":["West",95]}]}
{"op":"save","properties":{"modified":"2026-12-24T12:00:00Z"}}
```

The result has `ok`; `diagnostics`, with the faults of the policy, of the ops and of the rules of the first op, and the findings that the session introduced; and `carriedDiagnostics`, with the findings of the written workbook that the original workbook had too. The exit status is 0 when `ok` is `true`. The exit status is 1 when an op or the rules of the first op are at fault, a finding is as severe as `failOn`, or a file cannot be read or written. The exit status is 2 when the policy is not valid or the command line is not accepted. The page `diagnostics-write` explains why an op is `op_invalid` or `op_refused`.

## Check what you wrote

1. Call the MCP tool `verify` (CLI: `xlsx-graft verify`) on the written file. The policy of the server applies to the call.
2. Call `describe_sheet` (CLI: `xlsx-graft describe-sheet`) on the range you wrote. The write session does not calculate formulas, so the cached value of a formula, such as a total, can be the value from before the write. An unchanged total does not mean that the write failed. `describe_sheet` does not list a cell that has no value.

`xlsx-graft write` without `--policy` uses the default policy. No MCP tool returns the policy of the server. When the user gives you the policy file, pass the file with `--policy`. When the user does not, treat the result of the MCP tool `verify` as the verdict.

## Replace the original only when asked

Show the user the new path, the result of `verify` and the rows you changed. Ask the user whether to replace the original workbook, and replace the original only when the user says so.

## Pages

- `xlsx-graft://reference/write-ops`
- `xlsx-graft://reference/write-ops-workbook`
- `xlsx-graft://reference/write-ops-content`
- `xlsx-graft://reference/rows-json`
- `xlsx-graft://reference/diagnostics-write`
- `xlsx-graft://reference/verify`
- `xlsx-graft://reference/sheets`
- `xlsx-graft://reference/describe-sheet`
- `xlsx-graft://reference/defined-names`
