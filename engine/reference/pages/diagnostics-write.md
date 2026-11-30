---
title: Diagnostics: writing a package and the ops of a write session
summary: The diagnostic codes `write_entry_unreadable`, for a workbook that is edited and cannot be written because a zip entry of it cannot be read, `op_invalid`, for an op of a write session that is not valid, and `op_refused`, for an op the workbook refuses, one section per code.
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
- Decided by: none (`decidedBy` is `null`).
- Fix: none (`fix` is `null`). Correct the op; the `hint` says how for the reasons that have one.

| `reason` | What is wrong | `hint` | `location.pointer` |
| --- | --- | --- | --- |
| `too_large` | A line is longer than the most bytes a line may take, not counting its line break. The session stops there and reads no more. Parsing a line builds a JSON value tree that can take an order of magnitude more memory than the line's bytes, so a host sets the limit with that in mind. | The most bytes a line may take | none |
| `malformed` | A line is not JSON. | Where the parser stopped in the line, as `column 7` | none |
| `not_object` | A line is JSON but not an object. | empty | the whole op (`""`) |
| `required` | An object lacks a key it needs. | The key | the object that lacks it |
| `unknown_key` | An object has a key the op does not take. Only the first, in byte order of the key names, is reported. | The key it is likely meant to be, when it is the same key written in snake_case; else empty | the key |
| `wrong_type` | A value is not of the type its key takes. | The type, such as `a string`, `a number` or `an object` | the key |
| `out_of_range` | A value is outside the range its key takes. | The range, such as `1 to 409` | the key |
| `not_date` | A date is not written as `YYYY-MM-DDThh:mm:ssZ` (UTC, to the second), or is no date of the calendar. | `YYYY-MM-DDThh:mm:ssZ` | the key |
| `unknown_value` | The value of the key `op` is not one the engine takes (`create`, `open` or `save`). | The op it is likely meant to be, when the name is that op written in snake_case (`save_`); else empty | `/op` |
| `missing_open` | The first op is not `create` or `open`, or there is no op. | The op it is likely meant to be, when the name is `create` or `open` written in snake_case (such as `open_`); else empty | `/op` when there is an op, else none |
| `open_not_first` | A `create` or `open` is not the first op. | empty | `/op` |
| `missing_save` | The ops end without a `save`; `line` is the line after the last. | empty | none |
| `line_after_save` | An op follows the `save`. | empty | none |
| `input_given` | `create` makes a new workbook, but an input workbook was given to the session. | empty | `/op` |
| `input_missing` | `open` edits an input workbook, but none was given to the session. | empty | `/op` |
| `created_on_open` | `save` gives `properties.created` for a workbook that was opened, whose created date is kept. | empty | `/properties/created` |

A fault of the `rules` that `create` or `open` may take is reported as `rules_invalid` or `target_invalid`, not as `op_invalid`; its `location` has the `line` of the op and the `pointer` `/rules`, and its `args.key` says where in the rules.

## op_refused

An op of a write session is valid, but the engine cannot carry it out on the workbook it is applied to, because of what the workbook holds. The first one ends the session: no workbook is written. The `location` has the `line` of the op and the `pointer` of the place in it that cannot be carried out.

- Severity: `error`
- Args:
  - `reason` (string): Why the workbook refuses it, one of the values below. Reasons are snake_case.
  - `op` (string): The name of the op as its line writes it, always `save`.
  - `hint` (string): The value of the workbook that decided it, as the reason says.
- Decided by: none (`decidedBy` is `null`).
- Fix: none (`fix` is `null`). The workbook has to change; the `hint` names the part or relationship of the workbook that refuses the dates.

| `reason` | Why the workbook refuses | `hint` | `location.pointer` |
| --- | --- | --- | --- |
| `core_properties_external` | `save` gives dates, but the package's core properties relationship targets outside the package (`TargetMode="External"`), so there is no part to write them to. | The `Target` of the relationship | `/properties` |
| `relationships_unknown` | `save` gives dates, but the package's relationships are not all known (a core properties relationship targets no part of the package), so a relationship to a core properties part cannot be added without risking a repeated `Id`. | The source of the relationship, `/_rels/.rels` for the package | `/properties` |
