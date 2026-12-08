# A batch of rows as JSON

> **Audience: SDK and host authors.** The JSON a caller gives to write rows of a
> worksheet. The schema is [rows-json.schema.json](rows-json.schema.json) (JSON
> Schema draft 2020-12); the decoder is `xlsx_graft_host::rows::read_rows` in
> `engine/host/src/rows.rs`. Where the schema and the decoder differ, the
> decoder is right: the schema cannot state that a style name is declared, that
> a text is a real date, that rows come in ascending order, that a row left
> out of `row` is not past row 1,048,576, or that an integer is at most 2^53
> in absolute value (the schema accepts `9007199254740993`, the decoder
> refuses it).

```json
{
  "columns": [{"type": "date", "style": "date1"}, {"type": "number"}, {}],
  "rows": [
    {"row": 2, "cells": ["2024-01-01", 12.5, "a"]},
    {"height": 30, "cells": [{"error": "#N/A"}, null, {"string": "007", "style": "text1"}]}
  ]
}
```

## Shape

- The batch is an object of `columns` (optional) and `rows` (required). Any
  other key is refused, here and in every object below.
- `columns` is an array of at most 16,384 objects `{"type"?, "style"?}`; the
  element `i` declares column `i + 1`. It may be shorter than the cells of a
  row: a column not declared is `auto` with no cell format.
- `rows` is an array of `{"row"?: N, "height"?: H, "cells": [...]}`.
  - `row` is an integer from 1 to 1,048,576 (a number with a zero fraction,
    `2.0` or `1e1`, is accepted as the integer it is, as JSON Schema's
    `integer` has it; `2.5` is not). It may be left out: the row is then the
    row after the row before it in the batch, and the first row of a batch is
    the row after `last_row`, the last row written before the batch, which the
    caller gives to `read_rows` (0 when the rows follow none, so the first row
    left out of `row` is then row 1). A row left out of `row` that would be
    after row 1,048,576 is refused at that row (`RowAfterLast`).
  - `height` is the height of the row in points, a number from 0 to 409 (the
    greatest row height Excel accepts). It may be left out: the row has no
    height of its own. A number out of that range, `null` and a value that is
    not a number are refused. A row with a height and no cell is written, as
    an empty `<row>` with its height.
  - `cells` has at most 16,384 elements; the element `i` is the cell of column
    `i + 1`, and `null` writes no cell. The columns of the cells that are
    written ascend, as each cell's column is its position plus 1.
- The order of the rows (each after the one before, across batches too) is
  not checked when the batch is read: `RowsWriter::push` refuses a row that
  is not after the last row pushed, when `read_rows` has pushed it. A row
  left out of `row` is always after the row before it, so only a row that
  gives its `row` can be refused.

## Column types

A cell that is a plain JSON value (not an object) is read by its column's
type. A value of another kind is an error: it is never turned into a string.

| `type` | JSON it takes | The cell holds |
| --- | --- | --- |
| `auto` (default) | string, number or boolean | a string, a number or a boolean |
| `string` | a string | the string, as it is (`"007"` stays `007`) |
| `number` | a number | an integer if it is an integer of at most 2^53 in absolute value, otherwise a floating point number (see below) |
| `bool` | a boolean | the boolean |
| `date` | `"YYYY-MM-DD"` | a date |
| `time` | `"hh:mm"`, `"hh:mm:ss"` or `"hh:mm:ss.s…"` | a time of day |
| `datetime` | `"YYYY-MM-DDThh:mm"`, with `:ss` and `.s…` optional | a date and a time of day |
| `duration` | `"h…:mm"`, `"h…:mm:ss"` or `"h…:mm:ss.s…"`, 1 to 8 hour digits | an elapsed time (`"36:15:00"` is 36 hours 15 minutes) |

The names are lower case (`datetime`, not `dateTime`). The forms are those of
`Date::from_iso`, `Time::from_iso`, `DateTime::from_iso` and
`Elapsed::from_clock_text` in xlsx-graft-cell: no sign, no time zone, seconds
rounded to the millisecond, minutes and seconds at most 59. A date is not
accepted as a serial number. A date, a date-time or an elapsed time that has
no serial date-time passes the decoder, and `RowsWriter::push` refuses it with
`CellRefused` (`DateOutOfRange`). That is a date before the first day of the
date system (`0001-01-01` in the 1900 system), and an elapsed time of about
71,003,184 hours or more in the 1900 system or of about 70,968,096 hours or
more in the 1904 system.

An integer in the `i64` or `u64` range is read as an integer when its absolute
value is at most 2^53 (9007199254740992), and refused when it is past it
(`InexactInteger`): a cell's number is an `f64`, which cannot hold every
integer past 2^53, so an identifier of 19 digits is refused rather than
rounded without a word. Any other number is read as a floating point number
(`f64`) and is rounded: a decimal, `1e20`, and an integer past the `u64` range
(`18446744073709551616`, `-9223372036854775809`), which `serde_json` reads as
an `f64`. Give such a value as a string in a `string` column or with the
`string` tag.

## Tagged cells

A cell that is an object has at most one tag besides `style`:

| Object | The cell holds |
| --- | --- |
| `{"string": s}`, `{"number": n}`, `{"bool": b}`, `{"date": s}`, `{"time": s}`, `{"datetime": s}`, `{"duration": s}` | the value, read as the type of the tag, whatever the column's type is |
| `{"error": "#N/A"}` | an error value: `#NULL!`, `#DIV/0!`, `#VALUE!`, `#REF!`, `#NAME?`, `#NUM!`, `#N/A` or `#GETTING_DATA`, exactly as written |
| `{"formula": f, "result"?: r, "array"?: a}` | a formula cell (see below) |
| `{"value": v}` | `v` read by the column's type; `{"value": null}` is an empty cell |
| `{}` or `{"style": "x"}` | no value: an empty cell, whose cell format is the cell's own `style`, otherwise its column's `style`, otherwise none |

Two tags (`{"string": "a", "number": 1}`), or a tag that is not in the table
(`auto` included), is an error.

## Formulas

`{"formula": "SUM(B1:B3)"}` is a formula cell. The text is written without the
`=` and with the names of the functions as the user writes them in Excel
(`SEQUENCE(3)`): the engine adds the prefix a workbook stores (`_xlfn.`,
`_xlws.`) from its compat table. A text that Excel would not read, or that the
engine cannot write, is refused with the reason of `formula::prepare` of
xlsx-graft-write (`op_invalid`, `formula_*`; see `diagnostics-write.md`): it
starts with `=`, cannot be read whole, calls a function whose prefix the table
does not say, has whitespace between a name and `(`, uses `#` (write
`ANCHORARRAY(…)`) or `@` (write `SINGLE(…)`), or is past 8,192 UTF-16 code
units. A value of the tag that is not a string is a wrong type.

A text of more than 16,384 UTF-16 code units, twice the 8,192 Excel allows, is
`formula_too_long` (`args.max` 8192) without `prepare` being called on it, so
that reading a long formula does not take memory in proportion to its length. It is twice and not
once because `prepare` adds the prefixes a workbook stores and takes away the
ones the text already wrote, so a text a little past 8,192 can still be within
it once prepared, which `prepare` accepts. As this limit is applied first, a
text over it is `formula_too_long` even when it also starts with `=` or has
another fault.

Two keys go with `formula`, and are refused on a cell that has another tag:

- `array` is a string, a range of cells (`E3:G5`, its corners in either
  order) or one cell, whose top-left cell must be the cell the formula is
  written in (`array_not_at_cell`); the cell is the one at its position in the
  row. The formula is then an array formula over that range. The other cells
  of the range are written by the caller.
- `result` is the value the formula was last calculated to: a string, a
  number (by the rule of a cell's number: an integer past 2^53 is refused) or
  a boolean. Any other JSON value is a wrong type. It is written as the
  cell's cached value, when the cached values are written (below). It is
  checked in every case.

A formula that spills (one that calls `SEQUENCE`, `FILTER` and the like, which
`formula::prepare` says) is a dynamic array formula: its range is `array`, or
the cell itself when there is none, and it takes the number of the dynamic
array entry of the workbook's metadata part, which the session adds when the
workbook has none. The faults come in this order: the formula, the `array`,
then the `result`.

A session that writes a formula asks Excel to calculate the workbook when it is
opened (`calcPr fullCalcOnLoad="1"`). When the rules' `targets` name an
application other than Excel, the session also removes the cached values of the
formulas of the worksheets the workbook had, does not write any `result` and
sets the `Application` of `docProps/app.xml` to `xlsx-graft`, because another
application does not calculate the cached values the way Excel does.

The range of an `array` and the spill range of a formula are not checked
against other array formulas, merged cells or tables: a range that overlaps
one of them is written as it is, and Excel asks to repair such a workbook.

## Cell formats

`style` is a name; the caller gives the decoder the function that turns a name
into the number of a cell format (`cellXfs`), and a name it does not know is
an error. A cell's format is the cell's own `style`, otherwise its column's
`style`, otherwise none. A cell that is `null` has no format since it is not
written.

## Reading and errors

`read_rows` reads the bytes of the batch and calls the caller's `push` with
each row as soon as the row is read and checked, in the order of the JSON, so
the memory it takes does not grow with the number of rows: it holds the
`columns` and the one row being read, which has at most 16,384 cells. It builds
no `serde_json::Value` of the batch. The bytes are read up to three times, by
parsers that keep only what each needs: the keys of the object, the last
`columns`, and the last `rows`. A key that an object writes twice has the value
written last, as it has in a `serde_json::Value` (a value that is not the last
is read for the syntax of the JSON and then dropped).

The reading stops at the first fault, in this order:

1. The bytes are not JSON (`NotJson`, with the column the parser stopped at) or
   not an object (`NotObject`). Nothing is pushed.
2. The keys of the batch that it does not take: the first unknown key, in
   dictionary order (byte order of the names).
3. `columns`: its type (`NotArray`, at the key `columns`), then the number of
   its elements (more than 16,384 is `TooManyCells`, before any column is
   checked), then each column from the first; in a column, its keys, then
   `type`, then `style`.
4. `rows`: whether it is there (`MissingKey`) and an array (`NotArray`).
5. Then each row, in the order the document writes them. Each is read
   whole, checked, and then pushed, so a fault of a row is found after the rows
   before it were pushed, and the error `push` returns for a row is found before
   the fault of a row after it: row 2's `row_out_of_order` is reported before a
   type fault in row 3. In a row the order of the checks does not depend on
   the order the row writes its keys in: its keys, `row`, `height`, `cells`
   (whether it is there, an array, and has at most 16,384 elements), then each
   cell; in a tagged cell, `style`, then the number of tags, then the tag. An
   element of `rows` that is not an object is `NotObject`.

The rows before a fault stay pushed when the fault is found. A caller that
pushes them to a `RowsWriter` has pushed those rows; the write session that
reads a `rows` op this way ends in failure at the fault, writes no workbook,
and so the result does not change.

An error is a `RowsReadError`: `Json` with a `RowsJsonError`, or `Push` with the
error `push` returned, the position of the row in `rows` and whether the row
gave its `row`. A `RowsJsonError` has where it is (`JsonAt`: the batch, the
`columns` key, a column, a row, or a cell with its row's position and number
and how the text of the cell is written) and why (`RowsJsonReason`): not JSON,
not an object or array, a missing or unknown key, a row number that is not an
integer from 1 to 1,048,576 (or, `RowAfterLast`, a row left out of `row` that
is after row 1,048,576), a row height out of range, an unknown column type, an
undeclared style, more than one tag, a value of the wrong kind for its type, a
`result` that is not a number, a string or a boolean, a formula the engine
refuses, an `array` that is not a range of cells or does not start at the
formula's cell, a text that is not the date, time, date-time, elapsed time or
error value it stands for, an integer past 2^53 in absolute value, or more than
16,384 cells or columns. A name an error holds (a key, a type, a style) is cut
to 64 bytes, and is displayed escaped, in quotes.
