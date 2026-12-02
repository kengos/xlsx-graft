# A batch of rows as JSON

> **Audience: SDK and host authors.** The JSON a caller gives to write rows of a
> worksheet. The schema is [rows-json.schema.json](rows-json.schema.json) (JSON
> Schema draft 2020-12); the decoder is `xlsx_graft_host::rows::RowsBatch` in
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
    caller gives to `RowsBatch::decode_after` (`decode` is `decode_after` with
    `last_row` 0, so the first row left out of `row` is row 1). A row
    that would be after row 1,048,576 is refused as a row number out of
    range, at that row.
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
  is not after the last row pushed. A row left out of `row` is always after
  the row before it, so only a row that gives its `row` can be refused.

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
| `{"value": v}` | `v` read by the column's type; `{"value": null}` is an empty cell |
| `{}` or `{"style": "x"}` | no value: an empty cell, whose cell format is the cell's own `style`, otherwise its column's `style`, otherwise none |

Two tags (`{"string": "a", "number": 1}`), or a tag that is not in the table
(`auto` included), is an error.

## Cell formats

`style` is a name; the caller gives the decoder the function that turns a name
into the number of a cell format (`cellXfs`), and a name it does not know is
an error. A cell's format is the cell's own `style`, otherwise its column's
`style`, otherwise none. A cell that is `null` has no format since it is not
written.

## Errors

The decoder checks all of the batch and returns either all its rows or one
error: the first fault in a fixed order, which is not the order of the
document. The keys of an object are taken in the order of `serde_json::Map`: dictionary
order unless `serde_json`'s `preserve_order` is enabled (so the first unknown
key of an object is the first in that order), the elements of an array
from the first. The order is: the keys of the batch, `columns`, `rows`; in a
row, its keys, `row`, `height`, `cells`, then each cell; in a tagged cell, `style`, then
the number of tags, then the tag. An error has where it is (`JsonAt`: the batch, a
column, a row, or a cell with its row's position and number) and why
(`RowsJsonReason`): not an object or array, a missing or unknown key, a row
number out of range (or a row left out of `row` that is after row 1,048,576),
a row height out of range, an unknown column type, an undeclared style, more than
one tag, a value of the wrong kind for its type, a text that is not the date,
time, date-time, elapsed time or error value it stands for, an integer past
2^53 in absolute value, or more than 16,384
cells or columns. A name an error holds (a key, a type, a style) is cut to 64
bytes, and is displayed escaped, in quotes.
