# xlsx-graft (Python)

Python bindings for [xlsx-graft](https://github.com/kengos/xlsx-graft), an
engine that reads, verifies, creates and edits xlsx workbooks. The engine is
a shared C library (`libxlsx_graft_capi`) loaded through ctypes.

## Reading a sheet's rows

```python
import sys

from xlsx_graft import XlsxReader

with XlsxReader.open("book.xlsx") as book:
    for sheet in book.sheets():
        print(f"{sheet.index} {sheet.name} ({sheet.kind}, {sheet.state})")
    for row in book.sheet("Data").rows():
        print(f"{row.number}: {row.values}")

result = book.result
if result.error:
    print(f"{result.error.code}: {result.error.message}", file=sys.stderr)
for d in result.diagnostics:
    print(f"{d.severity} {d.code}: {d.message}", file=sys.stderr)
```

- `XlsxReader.open_bytes(data)` reads a workbook from its bytes (anything
  bytes-like, copied when called).
- `book.sheet()` takes a name (letter case aside) or an index (from 0,
  hidden sheets and chartsheets counted); the first sheet when given
  neither. To look for a sheet, look in `book.sheets()`: a sheet asked for
  and refused fails the result.
- `rows()` is a generator that reads one row at a time. Only the rows the
  sheet writes come, each with its number from 1 and its values from
  column A, `None` where a column has none.
- The book is opened as the `with` block starts and closed when it ends,
  however it ends, and its rows with it. Using it outside the block raises
  `xlsx_graft.ClosedError`. An exception your block raises is yours: it
  comes out of the `with`, the book closed first.
- `book.result` says how the reading went, once the block has ended. Its
  value is always `None`: to keep the rows read before a problem stopped
  the reading, collect them in a variable outside the block. When an
  exception (Ctrl-C) cut the book's close short, it fails with
  `interrupted`, its diagnostics unread.
- The result is successful when nothing stopped the call and no diagnostic
  is an error, as `xlsx-graft read`'s `ok`. Nothing leaves your block
  early: a file that cannot be opened or an unreadable workbook lists no
  sheets, a sheet refused reads no rows, and `result.error.code` says why
  (`io`, `workbook_unreadable`, `sheet_not_found`, `sheet_ambiguous`,
  `sheet_not_worksheet`, `sheet_unreadable`, ...). A problem inside the
  sheet stops its rows; its diagnostic says what and where.

| Cell | Python |
| --- | --- |
| empty | `None` |
| string | `str` |
| number | `float` |
| boolean | `bool` |
| date | `datetime.date` |
| time of day | `datetime.time` |
| date-time | `datetime.datetime`, naive |
| elapsed time | `datetime.timedelta` |
| error | `xlsx_graft.CellError` (`text`, such as `"#N/A"`) |

A workbook's dates and times are wall-clock times with no zone, and are
given as such: no time zone is applied.

## Verifying a workbook

```python
import sys
import xlsx_graft

verifier = xlsx_graft.Verifier(policy={"max_formula_bytes": 32768, "fail_on": "warn"})
result = verifier.verify("book.xlsx", targets=["excel >= 2016"], allow_parts=["macro"])
print("ok" if result.success else "not ok")
for d in result.diagnostics:
    print(f"{d.severity} {d.code}: {d.message}", file=sys.stderr)
if result.error:
    print(f"{result.error.code}: {result.error.message}", file=sys.stderr)
```

- `Verifier(policy=)` takes the host's limits and rules as a dict, keys in
  snake_case or camelCase (the same policy file as the CLI's `--policy`, read
  with `json.load`, works). The engine checks it there: a policy it does not
  take raises `xlsx_graft.PolicyInvalidError` (a `ValueError`), whose
  `diagnostics` say what is wrong (for each key, a `policy_invalid`
  diagnostic).
- `verify(path, ...)` and `verify_bytes(data, ...)` take the rules of the call
  as keyword arguments, each optional: `targets=`, `best_effort=`,
  `allow_functions=`, `allow_parts=` (lists of strings) and `fail_on=`
  (`"warn"` to fail on a warning too).
- The result is successful when the engine's `ok` is true: no error
  diagnostic, and with `fail_on="warn"` (the call's or the policy's) no
  warning either, so such a result can fail with no error diagnostic.
  `result.value` is always `None`; `result.diagnostics` has what was found.
  `result.error` is set when the file cannot be read (`io`) or the call
  itself failed (`panic`, `null_arg`, `unknown_status`,
  `diagnostics_unreadable`). A fault of the rules is a `rules_invalid` or
  `target_invalid` diagnostic, and the workbook is not opened.
- A policy and rules that make more than 2 MiB of JSON, a NaN or an
  infinity, or a string (a key or a value) holding a lone surrogate (which
  UTF-8 cannot encode) raise `ValueError`; a value JSON cannot write, or a
  policy that is not a mapping, raises `TypeError`. Dicts and lists nested
  past Python's recursion limit raise `RecursionError`; a path or data of the
  wrong type raises Python's own `TypeError`. For a path that is not UTF-8,
  the package reads the file itself: if it cannot, the result is the `io`
  error and the rules are not checked.
- A verifier does not change once it is made: share one between threads, and
  call it from them at once.

## Viewing a workbook

```python
import sys
import xlsx_graft

viewer = xlsx_graft.Viewer()
tree = viewer.tree("book.xlsx").value
if tree:
    for part in tree.parts:
        print(f"{part.name} {part.content_type}")

result = viewer.describe_sheet("book.xlsx", sheet="Data", range="A1:H50", max_rows=20)
grid = result.value
if grid and grid.sheet:
    print(f"{grid.sheet.name}: {grid.shown}")
if grid:
    for row in grid.rows:
        print([(cell.ref, cell.value) for cell in row.cells])
if result.error:
    print(f"{result.error.code}: {result.error.message}", file=sys.stderr)
```

- `tree(path)` lists the parts of a workbook and the relationships between
  them (the engine's `tree`); `describe_sheet(path, ...)` shows the cells of
  one sheet (`describe-sheet`). `tree_bytes(data)` and
  `describe_sheet_bytes(data, ...)` take the workbook's bytes.
- `describe_sheet` takes `sheet=` (a name, or an `int` index; the first sheet
  without it), `range=` (an A1 range such as `"A1:H50"`), `max_rows=` (1 to
  10000, 100 without it) and `max_columns=` (1 to 1000, 30 without it), each
  optional. A view takes no policy: the limits are the CLI's defaults.
- The value is a `xlsx_graft.Tree` or `xlsx_graft.Grid`, frozen dataclasses
  with one attribute for each key of the engine's JSON (`relationships_known`
  for `relationshipsKnown`; see `Tree`, `TreePart`, `TreeRelationship`,
  `TreeTarget`, `Grid`, `GridTruncated`, `GridRow` and `GridCell`). Their
  lists are tuples. A cell's `value` is the JSON's value: a `str`, a `float`,
  an `int` of milliseconds for an elapsed time, a `bool`, and a `str` for a
  date, a time or a date-time. Names and text are made for display (control
  characters removed, long text cut), so they are not exact; read the rows
  with `XlsxReader` for exact values.
- The result is successful when the engine's `ok` is true, and its `value` is
  set also when it is not: a workbook with errors gives what could be read, a
  sheet that is not found (`error.code` `sheet_not_found`) gives a `Grid`
  whose `sheet` is `None`. `value` is `None` only when the call itself failed
  (`panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`, or `io`
  for a path that is not UTF-8 whose file the package cannot read).
- A value the engine refuses (`range="nope"`, `max_rows=0`, `sheet=1.5`)
  raises `ValueError` with the engine's message. So do an `int` beyond what a
  double holds, a NaN, an infinity, a string holding a lone surrogate and
  options of more than 2 MiB, before the engine is called; a value JSON cannot
  write raises `TypeError`.
- A viewer does not change once it is made: share one between threads, and
  call it from them at once.

## Writing a workbook

```python
import sys
from datetime import datetime, timezone

import xlsx_graft
from xlsx_graft import Cell


def build(book):
    book.style("Head", font={"bold": True})
    book.add_sheet("Report")
    book.rows(
        "Report",
        [
            [Cell.string("Item", style="Head"), Cell.string("Total", style="Head")],
            ["a", 1],
            ["b", 2],
        ],
        columns=[{"type": "string"}, {"type": "number"}],
    )
    book.cell("Report", "B4", Cell.formula("SUM(B2:B3)", result=3), style="Head")
    book.freeze_panes("Report", rows=1)


writer = xlsx_graft.Writer()
result = writer.create("out.xlsx", build, modified=datetime.now(timezone.utc))
print("saved" if result.success else "not saved")
for d in result.diagnostics:
    print(f"{d.severity} {d.code}: {d.message}", file=sys.stderr)
if result.error:
    print(f"{result.error.code}: {result.error.message}", file=sys.stderr)
```

Editing a workbook that exists writes the changed workbook to another file:

```python
def edit(book):
    book.style("Total", number_format="#,##0")
    book.cell("Report", "B2", 4200)
    book.cell("Report", "B4", style="Total")


edited = writer.open("out.xlsx", "edited.xlsx", edit, modified=datetime.now(timezone.utc))
```

`cell` with a value writes the value; with `style=` alone it writes the style
and keeps the cell's value, in this example the formula in B4.

A table, a link and a note:

```python
def report(book):
    book.add_sheet("Report")
    book.add_table("Report", "Sales", "A1", ["Item", "Amount"])
    book.rows("Report", [["a", 1], ["b", 2]])
    book.hyperlink("Report", "A2", url="https://example.com/guide")
    book.note("Report", "B2", "Check this", author="Kim")


reported = writer.create("report.xlsx", report, modified=datetime.now(timezone.utc))
```

On a sheet the session added, call `add_table` before the rows of the table.

- `Writer(policy=None, *, library=None)` takes the host's policy, as
  `Verifier` does; a policy the engine does not take raises
  `xlsx_graft.PolicyInvalidError`. There are four entry points, each taking
  a `build` function: `create(output, build)`, `create_bytes(build)`,
  `open(path, output, build)` and `open_bytes(data, build)`. The `_bytes`
  forms return the workbook in memory (`result.value.workbook`, `bytes`);
  `open_bytes` also takes its input as bytes. Each takes the rules of the
  call as keyword arguments, each optional: `targets=`, `best_effort=`,
  `allow_functions=`, `allow_parts=` and `fail_on=`; the dates `save` writes
  as `created=` and `modified=` (an aware `datetime` is written in UTC to the
  second, a `str` as it is; a naive `datetime`, or one whose year in UTC is
  outside 1 to 9999, raises `ValueError`; `open`
  and `open_bytes` take `modified=` only); and, for `create` and
  `create_bytes`, `default=` (the `default` of the `create` op, such as
  `{"font": {"name": "Yu Gothic", "size": 11}, "row_height": 20}`). Without
  `created=` and `modified=`, the engine writes no date, so the same ops
  make the same bytes (a sheet protected with a password aside, unless you
  give the `salt=` too).
- `build(book)` is the session. When it returns, the package sends `save` and
  the engine verifies the workbook and then writes it, replacing the file at
  `output` whole. When the result fails, the file at `output` stays as it was.
  The value `build` returns is not used. When `build` raises
  (`KeyboardInterrupt` too), nothing is saved and the file is not written; the
  exception is the caller's. `build` is called as a plain function: one that
  returns a coroutine, a generator, an async generator or another awaitable
  saves nothing and raises `TypeError`. When the session cannot be started
  (the engine cannot start the session's thread), `build` is not called and
  the result fails with an `io` error. An input that cannot be read is an `io`
  error too, but `build` is called: the session reads the input itself. The
  book has no `save` or `close`, and a book used after `build` returned raises
  `xlsx_graft.ClosedError`.
- There is one method on the book for each op except `create`, `open` and
  `save`: `add_sheet`, `rename_sheet`, `delete_sheet`, `move_sheet`,
  `set_sheet_state`, `activate_sheet`, `set_defined_name`,
  `remove_defined_name`, `style`, `rows`, `append_rows`, `replace_rows`,
  `cell`, `merge`, `unmerge`, `column_width`, `row_height`, `freeze_panes`,
  `protect_sheet`, `unprotect_sheet`, `add_table`, `auto_filter`, `hyperlink`
  and `note`. A value the op needs is a positional argument, in the order of
  the op's table in the reference pages `write-ops-workbook`,
  `write-ops-content`, `write-ops-tables` and `write-ops-links`
  (`xlsx-graft reference <page>`); a key it may leave out is a keyword
  argument. A keyword left out or `None` is not sent, and a positional `None`
  is sent as `null` (`column_width("Data", "B", None)` removes the width, and
  `auto_filter("Data", None)` the filter). The keys of a mapping such as
  `font=`, `allow=` or `target=` may be snake_case or camelCase. A method
  returns `None`. The package does not check the content of a value; the
  engine does, and stops the session for one it does not take. An op that has
  no method is written with `raw_op(mapping)`, with the engine's names as they
  are. The package holds the ops and sends them once 64 KiB are held, when
  `stopped` is read, when a row method is called, or when `build` ends.
- `add_table` writes the header row of a table: without `last_row=` the table
  ends at the last row the sheet has when the workbook is saved, whatever its
  columns, and at least at the row below the header (give it when something
  else is below the table; a given one is at least the row below the header
  row), `table_style="none"` is no style and left out is `TableStyleMedium2`.
  `auto_filter` with `None` removes the filter. `hyperlink` takes one of
  `url=`, `target=` and `defined_name=`, and writes no text and no format; it
  adds a link to a cell or a range, or replaces the link of the same range,
  and a link that shares a cell with another and has not the same range is
  refused when the workbook is saved (`hyperlink_overlap`). `note` replaces
  the note of the cell.
- `rows`, `append_rows` and `replace_rows` take rows: an iterable, read one at
  a time, each row a `list` or `tuple` of cells, or a mapping `{"row": 2,
  "height": 30, "cells": [...]}`. `columns=` is a sequence of `{"type": ...,
  "style": ...}` mappings. The package sends the rows as the lines of several
  ops of the same name on the same sheet, each line at most a size the package
  chooses, or at most the policy's `maxOpsLineBytes` when the policy's value
  is smaller, so the memory used does not grow with the number of rows; a row
  that leaves out `row` is numbered after the row before it, across lines too.
  A row that alone makes a line longer than this limit is sent alone, and the
  engine decides whether it is too large. A `str` or a value that is not
  iterable (`None`, a number) is sent as the value of `rows`, and the engine
  refuses it (`wrong_type`); `bytes` and `bytearray` raise `TypeError` (when
  the session has not stopped). A row method first sends the ops the package
  holds, and reads no rows when the session has stopped. It sends each op line
  once the line is complete, and when the engine stops the session at that
  line it reads no more rows (the row that closed the line has been read and
  is not sent); the iterable is not closed. When a cell raises (`TypeError` or
  `ValueError`) in the middle of the rows (or iterating over the rows raises),
  the op lines completed before that row have been sent; a `build` that
  catches the exception and goes on saves those rows, and the rows read after
  the last completed line are not sent; when the exception leaves `build`,
  nothing is saved. `rows` writes to a sheet the session added: a row must
  come after the last row written, and a `cell` after the last cell written,
  from the top down and left to right (otherwise `row_out_of_order` or
  `cell_behind_rows`); `append_rows` and `replace_rows` write to a sheet the
  opened workbook had. A style is declared with `style` before a cell or
  column uses it.
- A cell is `None` (a row writes no cell; `cell` empties the cell of a sheet
  the opened workbook had, and on a sheet the session added the engine refuses
  it without a `style=`: `required`), a `str`, an `int`, a `float` or a
  `bool` (read by the column's type), a `datetime.date`, a
  `datetime.time` or a `datetime.datetime` (a `time` or a `datetime` is written
  as its own wall-clock time, its time zone left out, truncated to the
  millisecond), a `datetime.timedelta` (an elapsed time, `h:mm:ss.sss`,
  truncated), an `xlsx_graft.CellError`, or a mapping with a tag
  (`{"formula": "SUM(B2:B3)", "result": 3}`). The static methods of
  `xlsx_graft.Cell` build the mapping: `Cell.string`, `number`, `bool`,
  `date`, `time`, `datetime`, `duration`, `error`, `value` and `formula`.
  They convert nothing but a `timedelta` given to `Cell.duration`: give
  `Cell.date` a `str` (`Cell.date(day.isoformat())`), or give the `date`
  itself as the cell; a `date` inside a mapping is not converted.
  `cell(sheet, at, style=...)` may leave the value out to write the style
  alone, keeping the cell's value.
- The engine ends a session at its first op that is not valid or is
  refused. `book.stopped` tells (reading it first sends the ops written so
  far); once it is true, the methods send nothing. The reason is in
  `result.diagnostics`, with the `line` of the op, and no file is written.
  A `build` that never asks goes on to its end and the same result comes.
  `result.value.stop` is an `xlsx_graft.WriteOutputStop(call, item)`: the
  number (from 0) of the call of `build` the engine stopped at, `raw_op`
  included, and, when the engine stopped at a row of the rows given to
  `rows`, `append_rows` or `replace_rows`, the `item`, the number (from 0)
  of the row among those rows. The `stop` is `None` when the session did not
  stop at a call of `build`; `item` is `None` when the stop is not at a row.
- The result is successful when the engine's `ok` is true; a session that
  stopped, or whose workbook did not verify, fails with `diagnostics` and no
  `error`. `result.error` is set when the host or the engine failed (`io`,
  `panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`).
  `result.value` is an `xlsx_graft.WriteOutput` (`workbook`, `sheets`,
  `styles_part`, `carried_diagnostics`, `stop`), also when the result
  failed; it is `None` only when the session could not be started or ended, or
  the package got no result JSON it could read. Its `repr` shows the
  workbook's length (`<N bytes>`), not its bytes.
- A `build` that is not callable, a date that is neither a `datetime` nor a
  `str`, a value JSON cannot write, a cell of a type the package does not
  convert (a `Decimal`, for example), and a cell mapping that has `style`
  while `style=` is given too raise `TypeError`. A path that is not UTF-8, a
  naive `datetime`, a `datetime` whose year in UTC is outside 1 to 9999, a
  NaN, an infinity or a lone surrogate in a value, and a
  cell mapping with a key the `cell` op sets itself (`op`, `sheet`, `at`)
  raise `ValueError`.
- A writer does not change once it is made: share one between threads, each
  making sessions of its own.
- An exception can interrupt the book while it holds or sends an op (a
  `KeyboardInterrupt`, or one a signal handler raises), and the package cannot
  tell then whether the engine took the op. A `build` that does not catch it
  ends as with any exception. When `build` catches it and goes on, nothing is
  saved: `book.stopped` is true, an op raises
  `xlsx_graft.SessionInterruptedError`, and so does the writer's call when
  `build` returns. Run the whole write again.
- Do not catch such an exception around an op and go on, even when
  `book.stopped` is false: the exception can also come before or after the
  package sends the op, or between two lines of rows, so none, some or all of the
  op may be written. Let the exception leave `build`, and run the whole write
  again. To save what is written so far on Ctrl-C, set a flag in a signal handler
  and leave the loop between two ops when it is set.
- An exception that comes while the engine saves the workbook, after `build`, can
  leave the workbook written: look at the output before you run the write again
  on a workbook it edits in place.
- Do not write in a signal handler: set a flag `build` reads. A handler that runs
  while the book holds or sends an op gets a `RuntimeError` from the book's
  methods. When the handler does not catch it, it interrupts the book as any
  exception does.

## The engine's version

```python
import sys

import xlsx_graft

result = xlsx_graft.version()
if result.success:
    print(result.value)
else:
    for d in result.diagnostics:
        print(f"{d.code}: {d.message}", file=sys.stderr)
```

Calls return a `xlsx_graft.Result` rather than raising. What raises is a
missing engine library (`xlsx_graft.LibraryNotFoundError`), a policy the
engine does not take (`xlsx_graft.PolicyInvalidError`), a book used outside
its `with` block or after its `build` function returned
(`xlsx_graft.ClosedError`), a write session an exception interrupted
(`xlsx_graft.SessionInterruptedError`), and a call made wrongly (`TypeError` or
`ValueError`: a sheet that is neither a name nor an index from 0, a book
entered twice, a result read before the book is closed, the values a
writer refuses, listed under Writing a workbook).

## Messages and their detail

A `Diagnostic`'s `message` is one short line. When it quotes a text (a path, a
sheet's name, an error of the operating system) in less than the whole of it,
`detail` is the same sentence whole. It is `None` otherwise, also where the
text cut may be the workbook's, and for a result that could not be read
(`diagnostics_unreadable`). So `d.detail or d.message` is the most a diagnostic
says:

```python
if result.error:
    # repr escapes a line break and what a terminal would act on.
    print(f"{result.error.code}: {result.error.detail or result.error.message!r}", file=sys.stderr)
```

Log `message`: it is one line. `detail` keeps line breaks and control
characters, so escape it before you write it to a log or a terminal.

`detail` is as long as what you passed, and always valid Unicode. A diagnostic
of `result.diagnostics` has none (`args["detail"]` of some codes is another
thing: the workbook's words).

## Where the engine library comes from

The package never downloads anything. It loads the first of:

1. the path in `XLSX_GRAFT_LIBRARY` (an empty value counts as unset)
2. the `library` argument, as in `xlsx_graft.version(library="/path/to/libxlsx_graft_capi.so")`
   or `XlsxReader.open(path, library=...)`
3. the copy shipped inside the wheel, in `xlsx_graft/native/`

The wheel for a platform ships the library, so `pip install xlsx-graft` needs
no engine of its own on Linux (glibc 2.36 or newer), macOS 11 or newer and
Windows x64. On any other platform pip installs the wheel with no engine, and
using it raises an error that names the three ways above.

Python 3.11 or newer. No dependencies.

## Development

Everything runs in Docker through `make` at the repository root; you need no
Python installed. See [docs/sdk.md](../../docs/sdk.md).

```sh
make sdk:verify:python
```
