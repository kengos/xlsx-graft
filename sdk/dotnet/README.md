# XlsxGraft (.NET)

.NET bindings for [xlsx-graft](https://github.com/kengos/xlsx-graft), an
engine that reads, verifies, creates and edits xlsx workbooks. The engine is a
shared C library (`libxlsx_graft_capi`) called through unmanaged function
pointers.

## Reading a sheet's rows

```csharp
using XlsxGraft;

var book = XlsxReader.Open("book.xlsx");
using (book)
{
    foreach (var sheet in book.Sheets())
    {
        Console.WriteLine($"{sheet.Index} {sheet.Name} ({sheet.Kind}, {sheet.State})");
    }

    foreach (var row in book.Sheet("Data").Rows())
    {
        Console.WriteLine($"{row.Number}: {string.Join(", ", row.Values)}");
    }
}

var result = book.Result;
if (result.Error is { } error)
{
    Console.Error.WriteLine($"{error.Code}: {error.Message}");
}

foreach (var d in result.Diagnostics)
{
    Console.Error.WriteLine($"{d.Severity} {d.Code}: {d.Message}");
}
```

- `XlsxReader.OpenBytes(data)` reads a workbook from its bytes (copied
  when called).
- `book.Sheet()` takes a name (letter case aside) or an index (from 0,
  hidden sheets and chartsheets counted); the first sheet when given
  neither. To look for a sheet, look in `book.Sheets()`: a sheet asked for
  and refused fails the result.
- `Rows()` reads one row at a time as it is enumerated. Only the rows the
  sheet writes come, each with its number from 1 and its values from
  column A, `null` where a column has none.
- The book is opened when `Open` returns and closed when its `using` block
  ends, however it ends, and its rows with it. Using it after raises
  `ObjectDisposedException`. An exception your block throws is yours: it
  comes out of the `using`, the book closed first.
- `book.Result` says how the reading went, once the book is disposed. It
  has no value: to keep the rows read before a problem stopped the
  reading, collect them in a variable outside the block.
- The result is successful when nothing stopped the call and no diagnostic
  is an error, as `xlsx-graft read`'s `ok`. Nothing leaves your block
  early: a file that cannot be opened or an unreadable workbook lists no
  sheets, a sheet refused reads no rows, and `result.Error.Code` says why
  (`io`, `workbook_unreadable`, `sheet_not_found`, `sheet_ambiguous`,
  `sheet_not_worksheet`, `sheet_unreadable`, ...). A problem inside the
  sheet stops its rows; its diagnostic says what and where.
- One book may be read from several threads: every call takes the book's
  lock.

| Cell | .NET |
| --- | --- |
| empty | `null` |
| string | `string` |
| number | `double` |
| boolean | `bool` |
| date | `DateOnly` |
| time of day | `TimeOnly` |
| date-time | `DateTime`, `Kind = Unspecified` |
| elapsed time | `TimeSpan` |
| error | `XlsxGraft.CellError` (`Text`, such as `"#N/A"`) |

A workbook's dates and times are wall-clock times with no zone, and are
given as such: no time zone is applied.

## Messages and their `Detail`

A `Diagnostic`'s `Message` is one short line. When it quotes a path, a sheet
name you gave or the operating system's words and cuts the text or takes a
character from it, `Detail` is the same message with the text whole, line feeds
and control characters included; otherwise `Detail` is `null`. So
`Detail ?? Message` is all there is to show:

```csharp
if (result.Error is { } error)
{
    // As JSON (System.Text.Json), which escapes a line feed and what a terminal would act on.
    Console.Error.WriteLine($"{error.Code}: {JsonSerializer.Serialize(error.Detail ?? error.Message)}");
}
```

Log `Message`: it is one line. `Detail` keeps line feeds and control
characters, and the diagnostic's `ToString()` holds it too, so escape them
before you write them to a log or a terminal.

`Detail` has no limit of its own: it is as long as the path, the name or the
operating system's sentence it quotes. It is always valid Unicode. What a
message quotes from the workbook stays cut, with no `Detail`, and so does the
reason a result could not be read (`diagnostics_unreadable`). The diagnostics
of `result.Diagnostics` have none (`detail` in `Args` of some codes is another
thing, the workbook's words).

## Verifying a workbook

```csharp
using System.Text.Json.Nodes;
using XlsxGraft;

var verifier = new Verifier(new JsonObject { ["maxFormulaBytes"] = 32768, ["failOn"] = "warn" });
var result = verifier.Verify("book.xlsx", targets: ["excel >= 2016"], allowParts: ["macro"]);
Console.WriteLine(result.Success ? "ok" : "not ok");
foreach (var d in result.Diagnostics)
{
    Console.Error.WriteLine($"{d.Severity} {d.Code}: {d.Message}");
}

if (result.Error is { } error)
{
    Console.Error.WriteLine($"{error.Code}: {error.Message}");
}
```

- `new Verifier(policy)` takes the host's limits and rules as a
  `System.Text.Json.Nodes.JsonObject`, with the engine's camelCase keys, which
  are not changed. The same policy file as the CLI's `--policy` is
  `JsonNode.Parse(File.ReadAllText("policy.json"))!.AsObject()`. The engine
  checks it there: a policy it does not take throws
  `XlsxGraft.PolicyInvalidException`, whose `Diagnostics` say what is wrong
  (for each key, a `policy_invalid` diagnostic).
- `Verify(path, ...)` and `VerifyBytes(data, ...)` take the rules of the call as
  named arguments, each optional: `targets`, `bestEffort`, `allowFunctions`,
  `allowParts` (any `IEnumerable<string>`) and `failOn` (`"warn"` to fail on a
  warning too). `VerifyBytes` pins `data` for the call and does not copy it,
  so it must not change meanwhile.
- The result is successful when the engine's `ok` is true: no error
  diagnostic, and with `failOn: "warn"` (the call's or the policy's) no warning
  either, so such a result can fail with no error diagnostic. A verify result
  has no value; `result.Diagnostics` has what was found. `result.Error` is set
  when the file cannot be read (`io`) or the call itself failed (`panic`,
  `null_arg`, `unknown_status`, `diagnostics_unreadable`). A fault of the rules
  is a `rules_invalid` or `target_invalid` diagnostic, and the workbook is not
  opened.
- A policy and rules that make more than 2 MiB of JSON, or a policy that holds
  a value JSON cannot write (`double.NaN`, a `Type`, nesting too deep), throw
  `ArgumentException`; a `null` path throws `ArgumentNullException`. For a path
  that is not Unicode (a lone surrogate), the package reads the file itself: if
  it cannot, the result is the `io` error and the rules are not checked.
- A verifier does not change once it is made: share one between threads, and
  call it from them at once.

## Viewing a workbook

```csharp
using XlsxGraft;

var viewer = new Viewer();
var tree = viewer.Tree("book.xlsx").Value;
foreach (var part in tree?.Parts ?? [])
{
    Console.WriteLine($"{part.Name} {part.ContentType}");
}

var result = viewer.DescribeSheet("book.xlsx", sheet: "Data", range: "A1:H50", maxRows: 20);
if (result.Value is { } grid)
{
    Console.WriteLine($"{grid.Sheet?.Name}: {grid.Shown}");
    foreach (var row in grid.Rows)
    {
        Console.WriteLine(string.Join(", ", row.Cells.Select(cell => $"{cell.Ref}={cell.Value}")));
    }
}

if (result.Error is { } error)
{
    Console.Error.WriteLine($"{error.Code}: {error.Message}");
}
```

- `Tree(path)` lists the parts of a workbook and the relationships between
  them (the engine's `tree`); `DescribeSheet(path, ...)` shows the cells of one
  sheet (`describe-sheet`). `TreeBytes(data)` and `DescribeSheetBytes(data, ...)`
  take the workbook's bytes, pin them for the call and do not copy them, so
  they must not change meanwhile.
- `DescribeSheet` takes `sheet` (a name) or `sheetIndex` (from 0), the first
  sheet without either; `range` (an A1 range such as `"A1:H50"`); `maxRows`
  (1 to 10000, 100 without it) and `maxColumns` (1 to 1000, 30 without it), each
  optional. A view takes no policy: the limits are the CLI's defaults.
- The value is a `Tree` or a `Grid`, immutable records with one property for
  each key of the engine's JSON (see `Tree`, `TreePart`, `TreeRelationship`,
  `TreeTarget`, `Grid`, `GridTruncated`, `GridRow` and `GridCell`). A cell's
  `Value` is the JSON's value: a `string` (also for a date, a time, a date-time
  and an error), a `bool`, a `long` for a number written as an integer (an
  elapsed time's milliseconds) and a `double` for any other number. A grid's
  `Sheet` is a `SheetInfo`, as `Book.Sheets()` gives. Names and text are made
  for display (control characters removed, long text cut), so they are not
  exact; read the rows with `Book` for exact values. The lists are compared by
  reference, so compare the records' contents, not the records.
- The result is successful when the engine's `ok` is true, and its `Value` is
  set also when it is not: a workbook with errors gives what could be read, a
  sheet that is not found (`Error.Code` `sheet_not_found`) gives a `Grid` whose
  `Sheet` is `null`. `Value` is `null` only when the call itself failed (`panic`,
  `null_arg`, `unknown_status`, `diagnostics_unreadable`, or `io` for a path
  that is not Unicode whose file the package cannot read).
- A value the engine refuses (`range: "nope"`, `maxRows: 0`, a `sheet` together
  with a `sheetIndex`) throws `ArgumentException` with the engine's message.
  So do a `sheet` or a `range` that holds a lone surrogate, and options of
  more than 2 MiB, before the engine is called; a `null` path throws
  `ArgumentNullException`.
- A viewer does not change once it is made: share one between threads, and
  call it from them at once.

## Writing a workbook

```csharp
using System.Text.Json.Nodes;
using XlsxGraft;

var writer = new Writer();
var result = writer.Create(
    "out.xlsx",
    session =>
    {
        session.Style("Head", font: new JsonObject { ["bold"] = true });
        session.AddSheet("Report");
        session.Rows(
            "Report",
            [
                new object?[] { Cell.String("Item", style: "Head"), Cell.String("Total", style: "Head") },
                new object?[] { "a", 1 },
                new object?[] { "b", 2 },
            ],
            columns: [new JsonObject { ["type"] = "string" }, new JsonObject { ["type"] = "number" }]);
        session.Cell("Report", "B4", Cell.Formula("SUM(B2:B3)", result: 3), style: "Head");
        session.FreezePanes("Report", rows: 1);
    },
    @default: new JsonObject { ["font"] = new JsonObject { ["name"] = "Yu Gothic", ["size"] = 11 }, ["rowHeight"] = 20 },
    modified: DateTimeOffset.UtcNow);
Console.WriteLine(result.Success ? "saved" : "not saved");
foreach (var d in result.Diagnostics)
{
    Console.Error.WriteLine($"{d.Severity} {d.Code}: {d.Message}");
}

if (result.Error is { } error)
{
    Console.Error.WriteLine($"{error.Code}: {error.Message}");
}
```

Editing a workbook that exists writes the changed workbook to another file:

```csharp
var edited = writer.Open(
    "out.xlsx",
    "edited.xlsx",
    session =>
    {
        session.Style("Total", numberFormat: "#,##0");
        session.Cell("Report", "B2", 4200);
        session.StyleCell("Report", "B4", "Total");
    },
    modified: DateTimeOffset.UtcNow);
```

`Cell` writes the value (`null` empties a cell of a sheet the opened
workbook had); `StyleCell` writes the style alone and keeps the cell's
value, in this example the formula in B4.

A table, a link and a note:

```csharp
var linked = writer.Create(
    "linked.xlsx",
    session =>
    {
        session.AddSheet("Report");
        session.AddTable("Report", "Sales", "A1", ["Item", "Total"]);
        session.Cell("Report", "D1", "Guide");
        session.Rows("Report", [new object?[] { "a", 1 }, new object?[] { "b", 2 }]);
        session.Hyperlink("Report", "D1", url: "https://example.com/guide");
        session.Note("Report", "B2", "Check this", author: "Kim");
    });
```

`AddTable` writes the header cells, so on a sheet the session added, call it
before the rows of the table. Without `lastRow` the table ends at the last row
the sheet has when the workbook is saved, whatever its columns, and at least at
the row below the header row; give it when something else is below the table.
A `lastRow` you give is at least the row below the header row.
`tableStyle: "none"` is no style (left out, it is `TableStyleMedium2`).
`AutoFilter(sheet, range)` gives a range filter buttons, and a `null` range
removes the filter. `Hyperlink` adds a link to a cell or a range, or replaces
the link of the same range; a link that shares a cell with another and has not
the same range is refused when the workbook is saved (`hyperlink_overlap`). It
takes one of `url`, `target` (a `JsonObject` with `sheet` and, optionally,
`range`) and `definedName`, and writes no text and no format. `Note` replaces
the note of the cell.

- `new Writer(policy, library)` takes the host's policy, as `Verifier`
  does; a policy the engine does not take throws
  `XlsxGraft.PolicyInvalidException`. There are four entry points, each
  taking a `build` function, an `Action<WriteSession>`:
  `Create(output, build)`, `CreateBytes(build)`, `Open(input, output, build)`
  and `OpenBytes(data, build)`. The `Bytes` forms return the workbook in
  memory (`result.Value.Workbook`, a `byte[]`); `OpenBytes` also takes its
  input as bytes, which it copies, so `data` need not be kept during
  `build`. Each takes the rules of the call as optional arguments:
  `targets`, `bestEffort`, `allowFunctions`, `allowParts` and `failOn`; the
  dates `save` writes as `created` and `modified`, each a `WriteDate`, which
  a `DateTime` or a `DateTimeOffset` converts to (written in UTC to the
  second; a `DateTime` of `Kind` `Unspecified` throws `ArgumentException`;
  `Open` and `OpenBytes` take `modified` only); and, for `Create` and
  `CreateBytes`, `@default` (the `default` of the `create` op: the font and
  the row height of the new workbook). Without `created` and `modified`,
  the engine writes no date, so the same ops make the same bytes (a sheet
  protected with a password aside, unless you give the `salt` too).
- `build` is the session. When it returns (also with a `return` from the
  middle of it), the package sends `save` and the engine verifies the workbook
  and then writes it, replacing the file at `output` whole. When the result
  fails, the file at `output` stays as it was. When `build` throws, nothing is
  saved and the file is not written; the call rethrows the same exception, not
  wrapped. `build` is called as a synchronous function: a lambda or a method
  that returns a `Task` does not compile as `build` (CS0619), and an `async`
  lambda held as an `Action<WriteSession>` throws `ArgumentException` before
  the session starts. A synchronous lambda that never reaches its end
  (`s => throw ...`) is CS0619 too and needs a cast to `Action<WriteSession>`. A
  synchronous lambda that calls an async function and returns without awaiting
  it (`s => { _ = FillAsync(s); }`) is not detected: the workbook is saved
  when the lambda returns, without the ops the async function writes later,
  and a session method the async function calls after that throws
  `ObjectDisposedException` inside the async function, not from `Create`. When
  the session cannot be started (the engine cannot start the session's
  thread), `build` is not called and the result fails with an `io` error. An
  input that cannot be read is an `io` error too, but `build` is called: the
  session reads the input itself. The session has no `Save` or `Close`, and a
  session used after `build` returned throws `ObjectDisposedException`.
- There is one method on the session for each op except `create`, `open` and
  `save`: `AddSheet`, `RenameSheet`, `DeleteSheet`, `MoveSheet`,
  `SetSheetState`, `ActivateSheet`, `SetDefinedName`, `RemoveDefinedName`,
  `Style`, `Rows`, `AppendRows`, `ReplaceRows`, `Cell`, `Merge`, `Unmerge`,
  `ColumnWidth`, `RowHeight`, `FreezePanes`, `ProtectSheet`, `UnprotectSheet`,
  `AddTable`, `AutoFilter`, `Hyperlink` and `Note`, and `StyleCell` for a
  `cell` op without a value. A value the op needs is a required argument, in
  the order of the op's table in the reference pages `write-ops-workbook`,
  `write-ops-content`, `write-ops-tables` and `write-ops-links`
  (`xlsx-graft reference <page>`); a key it may leave out is an optional
  argument. An optional argument left out or `null` is not sent, and a
  required `null` is sent as `null` (`ColumnWidth("Data", "B", null)` removes
  the width). The keys of a `JsonObject` such as `font` or `allow` may be
  snake_case or camelCase, and are sent in camelCase. A method returns
  nothing. The package does not check the content of a value; the engine does,
  and stops the session for one it does not take. An op that has no method is
  written with `RawOp(JsonObject)`, with the engine's names as they are. The
  package holds the ops and sends them once 64 KiB are held, when `Stopped()`
  is called, when a row method is called, or when `build` ends.
- `Rows`, `AppendRows` and `ReplaceRows` take rows: an
  `IEnumerable<object?>`, read one at a time with `foreach`, each row a
  sequence of cells (an array or a `JsonArray`, for example), a `JsonObject`
  `{"row": 2, "height": 30, "cells": [...]}` or a `WriteRow(Cells, Number,
  Height)`, the last two optional. `columns` is an `IEnumerable<JsonObject>`
  of `{"type": ..., "style": ...}`. The package sends the rows as the lines
  of several ops of the same name on the same sheet, each line at most a
  size the package chooses, or at most the policy's `maxOpsLineBytes` when
  the policy's value is smaller, so the memory used does not grow with the
  number of rows; a row that leaves out its number is numbered after the
  row before it, across lines too. A row that alone makes a line longer
  than this limit is sent alone, and the engine decides whether it is too
  large. `null` given as the rows is sent as `"rows":null`, which the engine
  refuses (`wrong_type`). A row method first sends the ops the package
  holds, and does not call `GetEnumerator` on the rows when the session has
  stopped. It sends each op line once the line is complete, and when the
  engine stops the session at that line it reads no more rows (the row that
  closed the line has been read and is not sent). The package disposes of
  the enumerator it got, also when it stops reading and when an exception
  is thrown. When a row method throws `ArgumentException` for a cell in the
  middle of the rows (or the enumerator throws), the op lines completed
  before that row have been sent; a `build` that catches the exception and
  goes on saves those rows, and the rows read after the last completed line
  are not sent; when the exception leaves `build`, nothing is saved. `Rows`
  writes to a sheet the session added: a row must come after the last row
  written, and a `Cell` after the last cell written, from the top down and
  left to right (otherwise `row_out_of_order` or `cell_behind_rows`);
  `AppendRows` and `ReplaceRows` write to a sheet the opened workbook had.
  A style is declared with `Style` before a cell or column uses it.
- A cell is converted as follows (a value of another type, such as a
  `decimal`, a `char` or an enum, throws `ArgumentException`):

| .NET | Cell |
| --- | --- |
| `null` | a row writes no cell; `Cell` empties the cell of a sheet the opened workbook had (on a sheet the session added, the engine refuses it without a `style`: `required`) |
| `string`, `bool`, an integer from `sbyte` to `ulong`, `double`, `float` | the value, read by the column's type |
| `DateOnly` | date |
| `DateTime`, `DateTimeOffset` | date-time, in the value's own wall-clock time (not converted to UTC), truncated to milliseconds |
| `TimeOnly` | time of day, truncated to milliseconds |
| `TimeSpan` | elapsed time (`h:mm:ss.sss`), truncated toward zero to milliseconds |
| `XlsxGraft.CellError` | error |
| `JsonObject` | a cell with a tag (`{"formula": "SUM(B2:B3)", "result": 3}`), as JSON |
| `JsonValue` | the JSON value it holds, read by the column's type |
| `JsonArray` | none: the array is sent as JSON, and the engine refuses it as a cell (`wrong_type`) |

- The static methods of `XlsxGraft.Cell` build the tagged `JsonObject`:
  `Cell.String`, `Number`, `Bool`, `Date`, `Time`, `DateTime`, `Duration`,
  `Error` and `Value`, each `(value, style)`, and
  `Cell.Formula(text, result, array, style)`. They convert nothing but a
  `TimeSpan` given to `Cell.Duration`: give `Cell.Date` a `string`
  (`Cell.Date(day.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture))`),
  or give the `DateOnly` itself as the cell. A `JsonValue` inside a
  `JsonObject` holds only JSON values: a `DateTime` or a `decimal` in one
  throws `ArgumentException`.
- The engine ends a session at its first op that is not valid or is
  refused. `session.Stopped()` tells (it first sends the ops written so
  far); once it is true, the methods send nothing. The reason is in
  `result.Diagnostics`, with the `line` of the op, and no file is written.
  A `build` that never asks goes on to its end and the same result comes.
  `result.Value.Stop` is a `WriteOutputStop(Call, Item)`: `Call` is the
  number (from 0) of the op method call, among those `build` made, that the
  engine stopped at (`RawOp`, `StyleCell` and a call that threw are counted
  too; `Stopped()` is not), and, when the engine stopped at a row of the
  rows given to `Rows`, `AppendRows` or `ReplaceRows`, the `Item`, the
  number (from 0) of the row among those rows. `Stop` is `null` when the session did not stop
  at a call of `build`; `Item` is `null` when the stop is not at a row.
- The result is successful when the engine's `ok` is true; a session that
  stopped, or whose workbook did not verify, fails with `Diagnostics` and
  no `Error`. `result.Error` is set when the host or the engine failed
  (`io`, `panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`).
  `result.Value` is a `WriteOutput` (`Workbook`, `Sheets`, `StylesPart`,
  `CarriedDiagnostics`, `Stop`), also when the result failed; it is `null`
  only when the session could not be started or ended, or the package got
  no result JSON it could read. Its `ToString` shows the workbook's length
  (`<N bytes>`), not its bytes.
- A `null` `build`, `output` or `input` throws `ArgumentNullException`. An
  async `build`, a `DateTime` of `Kind` `Unspecified` (or
  `default(WriteDate)`), a path that is not Unicode, a value JSON cannot
  write in an op, a cell or `@default` (a NaN, an infinity, a lone
  surrogate, a `JsonValue` holding what is not a JSON value, the same key
  twice in a parsed object, or nesting more than 1000 deep), a policy JSON
  cannot write, a cell of a type the table does not list, a value that
  `Cell.Value` or the `result` of `Cell.Formula` does not take (only `null`,
  `string`, `bool`, the integers, `double`, `float` and `JsonNode`), an
  element of the rows that is not a row (a dictionary, a `string`, `null`,
  a number), a column width or a row height that is a NaN or an infinity,
  and a cell `JsonObject` with a key the `cell` op sets itself (`op`,
  `sheet`, `at`), or with `style` while the `style` argument is given too,
  throw `ArgumentException`.
- A writer does not change once it is made: share one between threads, each
  making sessions of its own.

## The engine's version

```csharp
var result = XlsxGraft.Engine.Version();
if (result.Success)
{
    Console.WriteLine(result.Value);
}
else
{
    foreach (var d in result.Diagnostics)
    {
        Console.Error.WriteLine($"{d.Code}: {d.Message}");
    }
}
```

Calls return a `XlsxGraft.Result` rather than throwing. What throws is a
missing engine library (`XlsxGraft.LibraryNotFoundException`), a verifier or
writer policy the engine does not take (`XlsxGraft.PolicyInvalidException`), a
book used after it is disposed or a write session used after `build` returned
(`ObjectDisposedException`), an exception a `build` function throws (not
wrapped), and a call made wrongly (`ArgumentNullException`,
`ArgumentException` for an argument the package does not take, as listed under
[Writing a workbook](#writing-a-workbook), `ArgumentOutOfRangeException` for
an index below 0, `InvalidOperationException` for a result read before the
book is disposed).

## Where the engine library comes from

The package never downloads anything. It loads the first of:

1. the path in `XLSX_GRAFT_LIBRARY` (an empty value counts as unset)
2. the `library` argument, as in `Engine.Version(library: "/path/to/libxlsx_graft_capi.so")`
   or `XlsxReader.Open(path, library: ...)`
3. the library the package ships: in `runtimes/<rid>/native/` beside the
   application (NuGet copies the one for the machine's runtime identifier into a
   build's output), or beside the application itself (what a publish for one
   runtime writes)

The libraries are built for Linux with glibc 2.36 or newer, macOS and Windows
x64; on Alpine (musl) the library is found and fails to load, and the error says
so.

.NET 10 or newer. No dependencies.

## Development

Everything runs in Docker through `make` at the repository root; you need no
.NET installed. See [docs/sdk.md](../../docs/sdk.md).

```sh
make sdk:verify:dotnet
```
