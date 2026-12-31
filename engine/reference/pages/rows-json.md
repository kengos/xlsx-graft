---
title: Rows and cells as JSON
summary: How the cells of a rows, appendRows, replaceRows or cell op are written - the columns, the types of plain values, tagged cells, formulas and cell formats.
tools: []
---

# Rows and cells as JSON

This page says how to write the `rows` and `columns` of a `rows`, `appendRows` or `replaceRows` op, and the value and `style` of a `cell` op (see `write-ops-content`; the op's other keys are described there). A `cell` op is written as a tagged cell of a row, with the keys `op`, `sheet`, `at` and `replaceFormat` besides. The JSON Schema of the cells is part of `write-ops-schema`. Where the Schema and what a session accepts differ, a session is right: the Schema cannot state that a style name is declared, that a text is a real date, that rows come in ascending order, that a row left out of `row` is not past row 1,048,576, that an integer is at most 2^53 in absolute value (the Schema accepts `9007199254740993`, a session refuses it), that an integer a key of an op takes, other than the `row` of a row, is written as a plain integer, without a decimal point or an exponent (the Schema accepts `2.0` and `2e0`, a session answers `wrong_type`; see `write-ops`), or that a `cell` op on a sheet the session added has a `style` or a value other than `null` (the Schema accepts `{"op":"cell","sheet":"S","at":"A1","value":null}`, which empties the cell of a sheet of an opened workbook, and a session answers `required` for a sheet it added).

```text
{"op":"rows","sheet":"Report","columns":[{"type":"date","style":"date1"},{"type":"number"},{}],"rows":[{"row":2,"cells":["2024-01-01",12.5,"a"]},{"height":30,"cells":[{"error":"#N/A"},null,{"string":"007","style":"text1"}]}]}
```

## Shape

- The op has `columns` (optional) and `rows` (required). Any other key besides `op` and `sheet` is `unknown_key`, here and in every object below.
- `columns` is an array of at most 16,384 objects `{"type"?, "style"?}`; the element `i` declares column `i + 1`. It may be shorter than the cells of a row: a column not declared is `auto` with no cell format.
- `rows` is an array of `{"row"?: N, "height"?: H, "cells": [...]}`.
  - `row` is an integer from 1 to 1,048,576 (a number with a zero fraction, `2.0` or `1e1`, is accepted as the integer it is; `2.5` is not). It may be left out: the row is then the row after the row before it in the op, and the first row of an op is the row after the last row written to the sheet before the op (so the first row left out of `row` is row 1 when no row has been written). A row left out of `row` that would be after row 1,048,576 is `out_of_range`.
  - `height` is the height of the row in points, a number from 0 to 409 (the greatest row height Excel accepts). It may be left out: the row has no height of its own. A number out of that range, `null` and a value that is not a number are refused. A row with a height and no cell is written, as an empty row with its height.
  - `cells` has at most 16,384 elements (more is `out_of_range`, hint `16384`); the element `i` is the cell of column `i + 1`, and `null` writes no cell.
- The rows must come from the top of the sheet down, each after the one before it, in the ops of a session too. A row that gives its `row` and is not after the last row written is the refusal `row_out_of_order`, with `args.row` and `args.lastRow`. A row left out of `row` is always after the row before it.

## Column types

A cell that is a plain JSON value (not an object) is read by its column's type. A value of another kind is `wrong_type`: it is never turned into a string.

| `type` | JSON it takes | The cell holds |
| --- | --- | --- |
| `auto` (default) | string, number or boolean | a string, a number or a boolean |
| `string` | a string | the string, as it is (`"007"` stays `007`) |
| `number` | a number | an integer if it is an integer of at most 2^53 in absolute value, otherwise a floating point number (see below) |
| `bool` | a boolean | the boolean |
| `date` | `"YYYY-MM-DD"` | a date |
| `time` | `"hh:mm"`, `"hh:mm:ss"` or `"hh:mm:ss.s..."` | a time of day |
| `datetime` | `"YYYY-MM-DDThh:mm"`, with `:ss` and `.s...` optional | a date and a time of day |
| `duration` | `"h...:mm"`, `"h...:mm:ss"` or `"h...:mm:ss.s..."`, 1 to 8 hour digits | an elapsed time (`"36:15:00"` is 36 hours 15 minutes) |

The names are lower case (`datetime`, not `dateTime`); a name that is not in the table is `unknown_value`. The forms are strict: no sign, no time zone, seconds rounded to the millisecond, minutes and seconds at most 59. A text that is not in the form its type takes is `value_text_invalid`, and the hint says the form. A date is not accepted as a serial number. A date, a date-time or an elapsed time that has no serial date-time in the workbook's date system is the refusal `date_out_of_range`: a date before the first day of the system (`1900-01-01` in the 1900 system), and an elapsed time of about 71,003,184 hours or more in the 1900 system or of about 70,968,096 hours or more in the 1904 system.

An integer is read as an integer when its absolute value is at most 2^53 (9007199254740992), and is `inexact_integer` when it is past it: a cell's number is a floating point number, which cannot hold every integer past 2^53, so an identifier of 19 digits is refused rather than rounded without a word. Any other number (a decimal, `1e20`, an integer past the 64-bit range such as `18446744073709551616`) is read as the 64-bit floating point number nearest to it. A floating point number written with 17 significant digits, or with the fewest digits that read back as it, is therefore stored as that same number, and further digits are rounded. A number too large for a 64-bit floating point number, such as `1e400`, is refused as `malformed`. Give a value whose further digits matter as a string in a `string` column or with the `string` tag.

## Tagged cells

A cell that is an object has at most one tag besides `style`:

| Object | The cell holds |
| --- | --- |
| `{"string": s}`, `{"number": n}`, `{"bool": b}`, `{"date": s}`, `{"time": s}`, `{"datetime": s}`, `{"duration": s}` | the value, read as the type of the tag, whatever the column's type is |
| `{"error": "#N/A"}` | an error value: `#NULL!`, `#DIV/0!`, `#VALUE!`, `#REF!`, `#NAME?`, `#NUM!`, `#N/A` or `#GETTING_DATA`, exactly as written |
| `{"formula": f, "result"?: r, "array"?: a}` | a formula cell (see below) |
| `{"value": v}` | `v` read by the column's type; `{"value": null}` is an empty cell |
| `{}` or `{"style": "x"}` | no value: an empty cell, whose cell format is the cell's own `style`, otherwise its column's `style`, otherwise none |

Two tags (`{"string": "a", "number": 1}`) are `tags_too_many`. A tag that is not in the table (`auto` included) is `unknown_key`.

## Formulas

`{"formula": "SUM(B1:B3)"}` is a formula cell. The text is written without the `=` and with the names of the functions as the user writes them in Excel (`SEQUENCE(3)`): the engine adds the prefix a workbook stores (`_xlfn.`, `_xlws.`) from its compatibility table. A text that Excel would not read, or that the engine cannot write, is refused with the reason `formula_*`: it starts with `=` (`formula_leading_equals`), is empty or only white space (`formula_malformed`), cannot be read whole (`formula_malformed`), calls a function whose prefix the table does not say (`formula_prefix_unknown`), has whitespace between a name and `(` (`formula_space_before_paren`), uses `#` (write `ANCHORARRAY(...)`: `formula_spill_operator`) or `@` (write `SINGLE(...)`: `formula_implicit_intersection`), has a required parameter after an optional one in a `LAMBDA` (`formula_required_after_optional`), or is past 8,192 UTF-16 code units (`formula_too_long`, `args.max` 8192). A value of the tag that is not a string is `wrong_type`.

A text of more than 16,384 UTF-16 code units is `formula_too_long` without being read further, so that a long formula does not take memory in proportion to its length; it is reported even when the text also starts with `=` or has another fault.

Two keys go with `formula`, and are `unknown_key` on a cell that has another tag:

- `array` is a string, a range of cells (`E3:G5`, its corners in either order) or one cell, whose top-left cell must be the cell the formula is written in (`array_not_at_cell`; the hint is that cell). A string that is not a range is `not_range`. The formula is then an array formula over that range. The other cells of the range are written by the caller.
- `result` is the value the formula was last calculated to: a string, a number (an integer past 2^53 is refused) or a boolean. Any other JSON value is `wrong_type`. It is written as the cell's cached value when the cached values are written (below).

A formula that spills (one that calls `SEQUENCE`, `FILTER` and the like) is a dynamic array formula: its range is `array`, or the cell itself when there is none, and it uses the dynamic array entry of the workbook's metadata part, which the session adds when the workbook has none. The faults come in this order: the formula, the `array`, then the `result`.

A session that writes a formula, or a value to a worksheet the workbook had, asks Excel to calculate the workbook when it is opened. When the rules' `targets` name an application other than Excel, the session also removes the cached values of the formulas of the worksheets the workbook had, does not write any `result` and sets the `Application` of `docProps/app.xml` to `xlsx-graft`, because another application does not calculate the cached values the way Excel does. On those worksheets it also removes the values of the other cells of the range of an array formula. A value an op of the session wrote there is removed too, except a string, which is written as an inline string and stays. On a sheet the session added, the values the ops wrote stay.

The range of an `array` and the spill range of a formula are not checked against other array formulas, merged cells or tables: a range that overlaps one of them is written as it is, and Excel asks to repair such a workbook. The one exception is the table whose rows `replaceRows` replaces: an array formula, or a formula that spills, in one of its columns is `table_array` (see `write-ops-tables`).

## Cell formats

`style` is the name of a style an earlier `style` op declared (see `write-ops-workbook`); a name no op declared is `style_undeclared`. A cell's format is the cell's own `style`, otherwise its column's `style`, otherwise none. A cell that is `null` has no format since it is not written.

## Faults

A fault is an `op_invalid` diagnostic whose `reason` and `location.pointer` say what is wrong and where, such as `/rows/2/cells/0`. Every reason is explained by `xlsx-graft reference diagnostics-write`.
