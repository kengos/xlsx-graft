# xlsx-graft (Java)

Java bindings for [xlsx-graft](https://github.com/kengos/xlsx-graft), an
engine that reads, verifies, creates and edits xlsx workbooks. The engine is a
shared C library (`libxlsx_graft_capi`) called through
[JNA](https://github.com/java-native-access/jna).

## Reading a sheet's rows

```java
import io.github.kengos.xlsxgraft.Book;
import io.github.kengos.xlsxgraft.Diagnostic;
import io.github.kengos.xlsxgraft.Result;
import io.github.kengos.xlsxgraft.Row;
import io.github.kengos.xlsxgraft.SheetInfo;
import io.github.kengos.xlsxgraft.XlsxReader;
import java.nio.file.Paths;

Book book = XlsxReader.open(Paths.get("book.xlsx"));
try (Book open = book) {
  for (SheetInfo sheet : open.sheets()) {
    System.out.println(sheet.index() + " " + sheet.name() + " (" + sheet.kind() + ", " + sheet.state() + ")");
  }

  for (Row row : open.sheet("Data").rows()) {
    System.out.println(row.number() + ": " + row.values());
  }
}

Result<Void> result = book.result();
if (result.error() != null) {
  System.err.println(result.error().code() + ": " + result.error().message());
}
for (Diagnostic d : result.diagnostics()) {
  System.err.println(d.severity() + " " + d.code() + ": " + d.message());
}
```

- `XlsxReader.openBytes(data)` reads a workbook from its bytes (copied
  when called).
- `book.sheet(...)` takes a name (letter case aside) or an index (from 0,
  hidden sheets and chartsheets counted); `book.sheet()` is the first
  sheet. To look for a sheet, look in `book.sheets()`: a sheet asked for
  and refused fails the result.
- `rows()` opens the sheet when called (a sheet refused fails the result
  then, iterated or not) and reads one row at a time as it is iterated,
  once. Only the rows
  the sheet writes come, each with its number from 1 and its values from
  column A, `null` where a column has none. Each call of `rows()` reads the
  sheet from its start.
- What the engine keeps of a sheet is freed when its last row is read, when
  its `Rows` is closed, or when the book is. To stop early and free it
  sooner, read the rows in a try-with-resources block of their own:
  `try (Rows rows = open.sheet("Data").rows()) { ... }`.
- The book is opened when `open` returns and closed when its
  try-with-resources block ends, however it ends, and its rows with it.
  Using it after throws `IllegalStateException`. An exception your block
  throws is yours: it comes out of the block, the book closed first.
- `book.result()` says how the reading went, once the book is closed. It
  has no value: to keep the rows read before a problem stopped the
  reading, collect them in a variable outside the block.
- The result is successful when nothing stopped the call and no diagnostic
  is an error, as `xlsx-graft read`'s `ok`. Nothing leaves your block
  early: a file that cannot be opened or an unreadable workbook lists no
  sheets, a sheet refused reads no rows, and `result.error().code()` says
  why (`io`, `workbook_unreadable`, `sheet_not_found`, `sheet_ambiguous`,
  `sheet_not_worksheet`, `sheet_unreadable`, ...). A problem inside the
  sheet stops its rows; its diagnostic says what and where.
- One book may be read from several threads: every call takes the book's
  lock.

| Cell | Java |
| --- | --- |
| empty | `null` |
| string | `String` |
| number | `Double` |
| boolean | `Boolean` |
| date | `java.time.LocalDate` |
| time of day | `java.time.LocalTime` |
| date-time | `java.time.LocalDateTime` |
| elapsed time | `java.time.Duration` |
| error | `io.github.kengos.xlsxgraft.CellError` (`text()`, such as `"#N/A"`) |

A workbook's dates and times are wall-clock times with no zone, and are
given as such: no time zone is applied.

## Messages and their `detail`

A `message()` that quotes a path, a sheet name you gave or the operating
system's words quotes it short, on one line. When that cuts the text or takes a
character from it, `detail()` is the same message with the text whole, line
feeds and control characters included; otherwise `detail()` is null. So this is
all there is to show:

```java
Diagnostic error = result.error();
if (error != null) {
  String whole = error.detail() != null ? error.detail() : error.message();
  // A line feed and what a terminal would act on are written as "?".
  System.err.println(error.code() + ": " + whole.replaceAll("\\p{C}", "?"));
}
```

Log `message()`: it is one line. `detail()` keeps line feeds and control
characters, so escape it before you write it to a log or a terminal. The
diagnostic's `toString()` has the message alone.

`detail()` has no limit of its own: it is as long as the path, the name or the
operating system's sentence it quotes. It is always valid Unicode, with no
unpaired surrogate. What a message quotes from the workbook stays cut, with no
`detail()`, and so does the reason a result could not be read
(`diagnostics_unreadable`). The diagnostics of `result.diagnostics()` have none
(`args().get("detail")` of some codes is another thing, the workbook's words).

## Verifying a workbook

```java
import io.github.kengos.xlsxgraft.Diagnostic;
import io.github.kengos.xlsxgraft.Result;
import io.github.kengos.xlsxgraft.Verifier;
import io.github.kengos.xlsxgraft.VerifyRules;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.Collections;

Verifier verifier =
    new Verifier(Collections.singletonMap("maxFormulaBytes", 32768));
Result<Void> result =
    verifier.verify(
        Paths.get("book.xlsx"),
        VerifyRules.none()
            .targets(Arrays.asList("excel >= 2016"))
            .allowParts(Arrays.asList("macro")));
System.out.println(result.success() ? "ok" : "not ok");
for (Diagnostic d : result.diagnostics()) {
  System.err.println(d.severity() + " " + d.code() + ": " + d.message());
}
if (result.error() != null) {
  System.err.println(result.error().code() + ": " + result.error().message());
}
```

- `new Verifier(policy)` takes the host's limits and rules as a `Map<String, ?>`
  (the same policy file as the CLI's `--policy` works when a JSON library reads
  it into a Map with whole numbers as `Integer` or `Long`; one that reads them
  as `Double` writes `1000000.0`, which the engine may refuse as a limit). The
  keys are the engine's, in camelCase (`maxEntries`, `failOn`, `forbid`), and
  are not changed. A value is a Map, a List, a String, a Boolean, null or a
  number. The engine checks the policy there: one it does not take throws
  `PolicyInvalidException`, whose `diagnostics()` say what is wrong (for each
  key, a `policy_invalid` diagnostic).
- `verify(path)` and `verifyBytes(data)` verify under the policy alone; the
  overloads with a `VerifyRules` add the rules of the call, each optional:
  `targets`, `bestEffort`, `allowFunctions`, `allowParts` (lists of Strings)
  and `failOn` (`"warn"` to fail on a warning too).
  `VerifyRules` does not change: each method returns a new one.
- The result is successful when the engine's `ok` is true: no error
  diagnostic, and with `failOn("warn")` (the call's or the policy's) no
  warning either, so such a result can fail with no error diagnostic.
  `result.value()` is always `null`; `result.diagnostics()` has what was found.
  `result.error()` is set when the file cannot be read (`io`) or the call
  itself failed (`panic`, `null_arg`, `unknown_status`,
  `diagnostics_unreadable`). A fault of the rules is a `rules_invalid` or
  `target_invalid` diagnostic, and the workbook is not opened.
- A policy and rules that make more than 2 MiB of JSON, a value JSON cannot
  write or text that cannot be encoded as UTF-8 (an unpaired surrogate) throw
  `IllegalArgumentException`; a null path, data or rules throw
  `NullPointerException`. For a path holding an unpaired surrogate (only a
  Windows file name can) the package reads the file itself: if it cannot, the
  result is the `io` error and the rules are not checked.
- `verifyBytes` does not copy `data`: the call reads the array while it runs
  (JNA passes it through JNI, which may copy or pin it), so do not change the
  array until the call returns.
- A `Verifier` does not change once it is made: share one between threads, and
  call it from them at once.

## Viewing a workbook

```java
import io.github.kengos.xlsxgraft.Grid;
import io.github.kengos.xlsxgraft.GridCell;
import io.github.kengos.xlsxgraft.GridRow;
import io.github.kengos.xlsxgraft.Result;
import io.github.kengos.xlsxgraft.SheetRequest;
import io.github.kengos.xlsxgraft.Tree;
import io.github.kengos.xlsxgraft.TreePart;
import io.github.kengos.xlsxgraft.Viewer;
import java.nio.file.Paths;

Viewer viewer = new Viewer();
Tree tree = viewer.tree(Paths.get("book.xlsx")).value();
if (tree != null) {
  for (TreePart part : tree.parts()) {
    System.out.println(part.name() + " " + part.contentType());
  }
}

Result<Grid> result =
    viewer.describeSheet(
        Paths.get("book.xlsx"),
        SheetRequest.first().sheet("Data").range("A1:H50").maxRows(20));
Grid grid = result.value();
if (grid != null && grid.sheet() != null) {
  System.out.println(grid.sheet().name() + ": " + grid.shown());
}
if (grid != null) {
  for (GridRow row : grid.rows()) {
    for (GridCell cell : row.cells()) {
      System.out.println(cell.ref() + " " + cell.value());
    }
  }
}
if (result.error() != null) {
  System.err.println(result.error().code() + ": " + result.error().message());
}
```

- `tree(path)` lists the parts of a workbook and the relationships between
  them (the engine's `tree`); `describeSheet(path, request)` shows the cells of
  one sheet (`describe-sheet`). `treeBytes(data)` and
  `describeSheetBytes(data, request)` take the workbook's bytes; `describeSheet`
  and `describeSheetBytes` without a request show the first sheet. The package
  does not copy `data`: the call reads the array while it runs, so do not
  change the array until the call returns.
- A `SheetRequest` takes `sheet(String)` (a name) or `sheetIndex(Integer)`, not
  both, `range(String)` (an A1 range such as `"A1:H50"`), `maxRows(Integer)` (1
  to 10000, 100 without it) and `maxColumns(Integer)` (1 to 1000, 30 without
  it), each optional; a value that is not given, or is null, is not passed to
  the engine. `SheetRequest.first()` gives none, and a `SheetRequest` does not
  change: each method returns a new one. A view takes no policy: the limits
  are the CLI's defaults.
- The value is a `Tree` or a `Grid`, with one accessor for each key of the
  engine's JSON (`relationshipsKnown()` for `relationshipsKnown`; see `Tree`,
  `TreePart`, `TreeRelationship`, `TreeTarget`, `Grid`, `GridTruncated`,
  `GridRow` and `GridCell`). Their lists cannot be changed, and they have no
  `equals`. A cell's `value()` is an `Object` as the JSON gives it: a
  `String`, a `Double`, a `Long` for a number written as an integer (an elapsed
  time's milliseconds), a `Boolean`, and a `String` for a date, a time or a
  date-time. A sheet's kind and state are the `SheetKind` and `SheetState` of
  `XlsxReader`'s `SheetInfo`, `UNKNOWN` for text the package does not know.
  Names and text are made for display (control characters removed, long text
  cut), so they are not exact; read the rows with `XlsxReader` for exact
  values.
- The result is successful when the engine's `ok` is true, and its `value()` is
  set also when it is not: a workbook with errors gives what could be read, a
  sheet that is not found (`error().code()` `sheet_not_found`) gives a `Grid`
  whose `sheet()` is `null`. `value()` is `null` only when the call itself
  failed (`panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`, or
  `io` for a path that is not UTF-8 whose file the package cannot read).
- A value the engine refuses (`range("nope")`, `maxRows(0)`, a `sheet` together
  with a `sheetIndex`) throws `IllegalArgumentException` with the engine's
  message. So do a name or a range holding an unpaired surrogate and options of
  more than 2 MiB, before the engine is called.
- A viewer does not change once it is made: share one between threads, and
  call it from them at once.

## Writing a workbook

```java
import io.github.kengos.xlsxgraft.Cell;
import io.github.kengos.xlsxgraft.Diagnostic;
import io.github.kengos.xlsxgraft.Result;
import io.github.kengos.xlsxgraft.StyleFormat;
import io.github.kengos.xlsxgraft.WriteCreateOptions;
import io.github.kengos.xlsxgraft.WriteOutput;
import io.github.kengos.xlsxgraft.Writer;
import java.nio.file.Paths;
import java.time.Instant;
import java.time.LocalDate;
import java.util.Arrays;
import java.util.Collections;

Writer writer = new Writer();
Result<WriteOutput> result =
    writer.create(
        Paths.get("out.xlsx"),
        WriteCreateOptions.none()
            .defaultFont("Yu Gothic", 11)
            .defaultRowHeight(20)
            .modified(Instant.now()),
        session -> {
          session.style(
              "Head", StyleFormat.none().font(Collections.singletonMap("bold", true)));
          session.style("Day", StyleFormat.none().numberFormat("yyyy/mm/dd"));
          session.addSheet("Report");
          session.rows(
              "Report",
              Arrays.asList(
                  new Object[] {
                    Cell.string("Item", "Head"),
                    Cell.string("Day", "Head"),
                    Cell.string("Total", "Head")
                  },
                  new Object[] {"a", LocalDate.of(2026, 1, 15), 1},
                  new Object[] {"b", LocalDate.of(2026, 1, 16), 2}),
              Arrays.asList(Collections.emptyMap(), Collections.singletonMap("style", "Day")));
          session.cell("Report", "C4", Cell.formula("SUM(C2:C3)", 3), "Head");
          session.columnWidth("Report", "B", 12);
          session.freezePanes("Report", 1, null);
        });
System.out.println(result.success() ? "saved" : "not saved");
for (Diagnostic d : result.diagnostics()) {
  System.err.println(d.severity() + " " + d.code() + ": " + d.message());
}
if (result.error() != null) {
  System.err.println(result.error().code() + ": " + result.error().message());
}
```

`create` calls the function given last, the `build` function, with a
`WriteSession`. When `build` returns, the package saves the workbook. The
classes of this SDK are all in the package `io.github.kengos.xlsxgraft`. The
examples below go on from this one: they use its `writer` and its imports.

Editing a workbook that exists writes the changed workbook to another file:

```java
import io.github.kengos.xlsxgraft.WriteOpenOptions;

Result<WriteOutput> edited =
    writer.open(
        Paths.get("out.xlsx"),
        Paths.get("edited.xlsx"),
        WriteOpenOptions.none().modified(Instant.now()),
        session -> {
          session.style("Total", StyleFormat.none().numberFormat("#,##0"));
          session.cell("Report", "C2", 4200);
          session.styleCell("Report", "C4", "Total");
        });
```

`cell` writes the value and keeps the format the cell had. A value of `null`
empties a cell of a sheet the opened workbook had, and keeps its format too.
`styleCell` writes the style alone and keeps the cell's value, in this example
the formula in C4. A style is laid over the format the cell had: what the style
does not give, such as a border, stays.

Rows may also come from a `Stream`, which the package reads one row at a time
and does not close. Here each line of `items.csv` is like `a,1`:

```java
import java.nio.file.Files;
import java.util.stream.Stream;

Result<WriteOutput> imported =
    writer.create(
        Paths.get("imported.xlsx"),
        session -> {
          session.addSheet("Items");
          try (Stream<String> lines = Files.lines(Paths.get("items.csv"))) {
            session.rows(
                "Items",
                lines
                    .map(line -> line.split(","))
                    .map(fields -> new Object[] {fields[0], Integer.valueOf(fields[1])}));
          }
        });
```

`Files.lines` throws `IOException`, so this call of `create` throws it too. A
`build` that throws no checked exception needs no `try` or `throws` at the
caller.

When the engine does not take a value, no file is written, and the result says
which call and which row it was:

```java
import java.util.List;

List<String> days = Arrays.asList("2026-01-15", "2026/01/16");
Result<WriteOutput> refused =
    writer.create(
        Paths.get("refused.xlsx"),
        session -> {
          session.addSheet("Days");
          session.rows(
              "Days",
              days.stream().map(day -> new Object[] {day}),
              Collections.singletonList(Collections.singletonMap("type", "date")));
        });
for (Diagnostic d : refused.diagnostics()) {
  System.err.println(d.severity() + " " + d.code() + ": " + d.message());
}
WriteOutput output = refused.value();
if (output != null && output.stop() != null) {
  System.err.println("stopped at call " + output.stop().call());
  Integer item = output.stop().item();
  if (item != null) {
    System.err.println("the row of " + days.get(item));
  }
}
```

It prints the diagnostic, `stopped at call 1` (calls are counted from 0, and
`addSheet` is call 0) and `the row of 2026/01/16`.

A table, a link and a note:

```java
import io.github.kengos.xlsxgraft.HyperlinkOptions;

Result<WriteOutput> linked =
    writer.create(
        Paths.get("linked.xlsx"),
        session -> {
          session.addSheet("Report");
          session.addTable("Report", "Sales", "A1", Arrays.asList("Item", "Total"));
          session.cell("Report", "D1", "Guide");
          session.rows("Report", Arrays.asList(new Object[] {"a", 1}, new Object[] {"b", 2}));
          session.hyperlink(
              "Report", "D1", HyperlinkOptions.none().url("https://example.com/guide"));
          session.note("Report", "B2", "Check this", "Kim");
        });
```

`addTable` writes the header cells, so on a sheet the session added, call it
before the rows of the table. A `TableOptions`, given last, has `lastRow`,
`tableStyle` (`"none"` is no style; left out, it is `TableStyleMedium2`) and
`filterButtons`. Without `lastRow` the table ends at the last row the sheet has
when the workbook is saved, whatever its columns, and at least at the row below
the header row; give it when something else is below the table. A `lastRow` you
give is at least the row below the header row. `autoFilter(sheet, range)` gives
a range filter buttons, and a `null` range removes the filter. `hyperlink` adds
a link to a cell or a range, or replaces the link of the same range; a link
that shares a cell with another and has not the same range is refused when the
workbook is saved (`hyperlink_overlap`). It takes a `HyperlinkOptions` with one
of `url`, `target(sheet)` or `target(sheet, range)`, and `definedName`, and
optionally `tooltip`; it writes no text and no format. `note` replaces the note
of the cell.

### Starting and ending a session

- `new Writer()` uses the engine's default policy. `new Writer(policy)` takes
  the host's policy, as `Verifier` does, and `new Writer(policy, library)` the
  path of the engine library too; a policy the engine does not take throws
  `PolicyInvalidException`. There are four entry points, each taking the
  `build` function last: `create(output, build)`, `createBytes(build)`,
  `open(input, output, build)` and `openBytes(data, build)`. The `Bytes` forms
  return the workbook in memory (`result.value().workbook()`, a `byte[]`, null
  when the result failed). The `data` of `openBytes` is the workbook to edit, a
  `byte[]`, copied before `build` is called.
- Each entry point also takes options, just before `build`. A
  `WriteCreateOptions` has `defaultFont(name, size)` and
  `defaultRowHeight(height)` (the font and the row height of the new workbook),
  `created(at)` and `modified(at)` (the dates written to the workbook, each a
  `java.time.Instant` of the years 1 to 9999 in UTC, cut to the second) and `rules(VerifyRules)` (the rules
  of the call, as for `Verifier`). A `WriteOpenOptions`, for `open` and
  `openBytes`, has `modified(at)` and `rules(VerifyRules)` only. Neither
  changes: each method returns a new one. For a new workbook, when you give one
  of the two dates, the other is the same. Without dates in the options the
  engine writes none, so the same ops make the same bytes (a sheet protected
  with a password aside, unless you give the `salt` too).
- `build` is a `WriteBuild<E>`, a function that takes the `WriteSession` and
  may throw `E`. When it returns, also with a `return` from the middle of it,
  the engine verifies the workbook and then writes it, replacing the file at
  `output` whole. When the result fails, the file at `output` stays as it was.
  The session has no `save` or `close`.
- When `build` throws, nothing is saved, and the call throws the same exception
  instance, not wrapped. To give up a session, throw. When `build` catches an
  exception and returns, the workbook is saved with the ops written before the
  exception. A `build` that throws checked exceptions of two types makes the
  call throw what the two have in common: `Exception` for an `IOException` and
  an `SQLException`.
- `build` is called as a synchronous function. The package cannot detect a
  `build` that starts asynchronous work and returns without waiting for it
  (`session -> fillAsync(session)`): the ops written after `build` returned are
  not saved, and the result is still a success. Finish asynchronous work that
  only gets data before you call the `Writer`; wait for asynchronous work that
  uses the session inside `build` (`session -> fillAsync(session).join()`). A
  test in which that work ends before `build` returns passes even when `build`
  does not wait for it.
- A session used after `build` returned throws `IllegalStateException`.
- Kotlin cannot infer `E`, so give it:
  `writer.create<RuntimeException>(path) { session -> session.addSheet("Report") }`.
- A writer does not change once it is made: share one between threads, each
  making sessions of its own.

### The methods of a session

- There is one method for each op except `create`, `open` and `save`, which the
  package sends itself. An argument in brackets may be left out:

  ```text
  addSheet(name, [position])                 cell(sheet, at, value, [style], [replaceFormat])
  renameSheet(sheet, name)                   styleCell(sheet, at, style, [replaceFormat])
  deleteSheet(sheet)                         merge(sheet, range, [clearValues])
  moveSheet(sheet, position)                 unmerge(sheet, range)
  setSheetState(sheet, state)                columnWidth(sheet, columns, width)
  activateSheet(sheet)                       rowHeight(sheet, row, height)
  setDefinedName(name, formula, [scope])     freezePanes(sheet, rows, columns)
  removeDefinedName(name, [scope])           protectSheet(sheet, [options])
  style(name, format)                        unprotectSheet(sheet)
  rows(sheet, rows, [columns])               autoFilter(sheet, range)
  appendRows(sheet, rows, [columns])         addTable(sheet, name, at, columns, [options])
  replaceRows(sheet, rows, [columns])        hyperlink(sheet, range, options)
  rawOp(op)                                  note(sheet, at, text, [author])
  stopped()
  ```

  The reference pages
  [write-ops-workbook](../../engine/reference/pages/write-ops-workbook.md),
  [write-ops-content](../../engine/reference/pages/write-ops-content.md),
  [write-ops-tables](../../engine/reference/pages/write-ops-tables.md) and
  [write-ops-links](../../engine/reference/pages/write-ops-links.md)
  describe each op. `styleCell` is a `cell` op without a value. An op that has
  no method is written with `rawOp(Map<String, ?>)`, with the engine's names
  as they are.
- `null` for an argument in brackets, and for `rows` or `columns` of
  `freezePanes`, is as if it were left out. `null` for another argument is sent
  as `null`: `columnWidth("Data", "B", null)` removes the width of a column of a
  sheet the opened workbook had. The `format` of `style` and the `options` of
  `protectSheet`, `addTable` and `hyperlink` must not be null
  (`NullPointerException`).
- `appendRows`, `replaceRows`, `unmerge`, `rowHeight`, `unprotectSheet`, a
  `clearValues` of `true` and a `replaceFormat` of `true` are for a sheet the
  opened workbook had; the engine refuses them on a sheet the session added.
  Give a row of an added sheet its height with the key `height` of `rows`.
- The package does not check the content of a value; the engine does, and stops
  the session for one it does not take.
- `style(name, format)` declares a style, once and before a cell or a column
  uses its name. The `StyleFormat` has `font`, `fill`, `border`, `alignment`
  and `protection`, each taking a `Map`, and `numberFormat`, taking the format
  code. A map has the keys of the `style` op, in snake_case or camelCase; a
  color is `"#RRGGBB"`, and a fill needs its `pattern` (for a fill of one color,
  `"solid"` with the color as `foreground`):

  ```text
  font:      name, size, bold, italic, strike, underline, color, verticalAlign
  fill:      pattern ("solid", ...), foreground, background
  border:    left, right, top, bottom, diagonal (each a Map of style ("thin", ...) and color),
             diagonalUp, diagonalDown
  alignment: horizontal ("center", ...), vertical, wrapText, shrinkToFit, indent, textRotation
  protection: locked, hidden (both matter only on a protected sheet)
  ```

- `protectSheet(sheet)` protects a sheet without a password.
  `protectSheet(sheet, ProtectOptions.none())` does the same: `none()` means no
  options, not no protection. `ProtectOptions.none().password("secret")` sets a
  password, `salt(String)` (16 bytes in base64) and `spinCount(Integer)` set
  how its hash is made (the engine chooses them otherwise), and `allow(Map)`
  says what the protected sheet still allows, such as
  `Collections.singletonMap("formatColumns", true)`. The keys of `allow`, each
  a `Boolean`, are `selectLockedCells`, `selectUnlockedCells`, `formatCells`,
  `formatColumns`, `formatRows`, `insertColumns`, `insertRows`,
  `insertHyperlinks`, `deleteColumns`, `deleteRows`, `sort`, `autoFilter`,
  `pivotTables`, `editObjects` and `editScenarios`. The first two are `true`
  when left out, the others `false`.
- A `StyleFormat`, a `ProtectOptions`, a `TableOptions` and a
  `HyperlinkOptions` do not change: each method returns a new one.

### Rows

- `rows` writes to a sheet the session added; `appendRows` and `replaceRows`
  write to a sheet the opened workbook had, after its last row or in place of
  its rows.
- On a sheet the session added, write from the top down: a row, or a `cell`,
  must be below the last row written (`row_out_of_order`, `cell_behind_rows`).
  Only a row that `cell` began can go on, from left to right, with more calls of
  `cell`.
- A session writes rows to at most 8 sheets (`sheets_with_rows_too_many`). A
  sheet the session added counts once it has a row or a cell; a sheet the opened
  workbook had counts for `appendRows` and `replaceRows`, not for `cell`.
- The rows are an `Iterable` or a `Stream`. A row is an `Object[]` or an
  `Iterable` of cells, from column A, or a `Map` with the keys `row` (its
  number, from 1), `height` (in points) and `cells`, the first two optional. A
  row without a number is written below the row before it, also when that row
  was written by an earlier call. The first row of `appendRows` goes below the
  last row the workbook stores for the sheet, which may be a row that has only
  a format or a height, and below the rows that earlier calls of the session
  wrote.
- On a sheet the opened workbook had, once `appendRows` has written a row, a
  `cell` must be above the first row it wrote (`row_in_appended_rows`): give a
  row of totals below the rows as the last row of `appendRows`. Do not use
  `cell` and `replaceRows` on the same sheet: the engine refuses a `cell` after
  `replaceRows` (`rows_replaced`), and `replaceRows` after a `cell`
  (`rows_edited`). The same holds for `styleCell`, `rowHeight` and a `merge` that
  clears values.
- One `Object[]` given to `Arrays.asList(row)` or `Stream.of(row)` is not one
  row: Java makes each of its cells an element. Write a single row with
  `Collections.singletonList(row)` or `Stream.<Object[]>of(row)`.
- `columns`, the last argument, is an `Iterable<? extends Map<String, ?>>` (a
  `List<Map<String, ?>>`, for example), a `Map` for each column from A with the
  optional keys `type` and `style`. The `style` is that of the column's cells
  that the rows write without a style of their own. The `type` says how a plain
  value is read: without one, a `String` is a string, a number a number and a
  `Boolean` a boolean; with `"date"`, the `String` `"2026-01-15"` is a date. A
  `LocalDate` and a cell made with `Cell.string` keep their own type in any
  column, so write the header of a `"date"` column with `Cell.string("Day")`: a
  plain `String` there is read as a date and refused. The types are in the
  reference page [rows-json](../../engine/reference/pages/rows-json.md).
- The package reads the rows one at a time and sends them as one or more ops,
  so the memory it uses does not grow with the number of rows. When the engine
  stops the session, it reads no more rows.
- The package does not close a `Stream`: open it in a try-with-resources
  block, as in the example above. A `Stream` made with `flatMap` may hold all
  the elements of one inner stream in memory while it is read.
- An iterator cannot throw a checked exception: wrap it in an unchecked one,
  such as `UncheckedIOException`. The row method throws that exception as it is,
  so to give the caller of the `Writer` the checked one, catch the wrapper
  around the row method in `build` and throw its cause.
- When a cell is refused with an exception in the middle of the rows, or the
  iterator throws, some rows before it may have been sent already. A `build`
  that catches the exception and goes on saves those rows, so let the exception
  leave `build` unless you want a workbook with part of the rows.

### Cells

| Java | Cell |
| --- | --- |
| `null` | a row writes no cell; `cell` empties the cell of a sheet the opened workbook had (on a sheet the session added, the engine refuses it without a style: `required`) |
| `String`, `Boolean`, `Byte`, `Short`, `Integer`, `Long`, `Float`, `Double` | the value, read by the column's type; the engine refuses a `Long` past 2^53, so give a long identifier as `Cell.string(String.valueOf(id))` |
| `java.time.LocalDate` | date |
| `java.time.LocalDateTime`, `OffsetDateTime`, `ZonedDateTime` | date-time, in the value's own wall-clock time (not converted to UTC), truncated to milliseconds |
| `java.time.LocalTime` | time of day, truncated to milliseconds |
| `java.time.Duration` | elapsed time, truncated to milliseconds; the engine refuses a negative one |
| `io.github.kengos.xlsxgraft.CellError` | error (one that `XlsxReader` read; write a new one with `Cell.error("#N/A")`) |
| `Map` | a cell with a tag, as the methods of `Cell` make |

- **Give a date or a time a style with a number format**, on the cell or on its
  column, as the first example does. A workbook stores a date as a number:
  without such a format Excel shows the number, and `XlsxReader` reads it as a
  `Double`.
- A value of another type throws `IllegalArgumentException`, whose message says
  where it is and what to give instead. For a `BigDecimal`, give
  `price.doubleValue()`, which rounds a number of more than 15 digits, or
  `Cell.string(price.toPlainString())`, which keeps every digit as text. For a
  `BigInteger`, give `id.longValueExact()`, which the engine takes up to 2^53,
  or `Cell.string(id.toString())`. For an `Instant`, choose the zone:
  `LocalDateTime.ofInstant(at, zone)`. For the types of `java.sql`, give
  `date.toLocalDate()`, `time.toLocalTime()` or `timestamp.toLocalDateTime()`.
- The methods of `Cell` make a cell that says its type, each also with a style
  as the last argument: `Cell.string`, `number`, `bool`, `date`, `time`,
  `datetime`, `duration` and `error`. `Cell.value` makes one that is read by the
  column's type. `Cell.duration` takes a `Duration` or text; `Cell.date`, `time`
  and `datetime` take text (`Cell.date("2026-01-15", "Day")`); to write a
  `LocalDate`, give it as the cell itself.
- `Cell.formula(text)` is a formula, written without the `=`. In
  `Cell.formula(text, result)` the second argument is the value the formula was
  last calculated to, not a style; to give a style, write
  `Cell.formula(text, null, null, "Total")`, or give the style to `cell`. Excel
  calculates the workbook when it opens it; until then `XlsxReader` reads a formula without a
  result as `null`.
- A `Map` inside an argument (`font`, a cell, a column) holds only null,
  `String`, `Boolean`, the number types of the table, `Map` and `List`: a
  `LocalDate`, a `BigDecimal` or an array in one throws
  `IllegalArgumentException`.

### When a session stops, and the result

- The engine ends a session at its first op that is not valid or is refused.
  The reason is in `result.diagnostics()`, and no file is written. The methods
  then send nothing, so a `build` that never asks goes on to its end and the
  same result comes. A long `build` can ask `session.stopped()` and return
  early; asking first sends the ops written so far.
- `result.value().stop()` says where: `call()` is the number, from 0, of the
  method call on the session that the engine stopped at (every method counts,
  `style`, `rawOp` and a call that threw too, but not `stopped()`), and
  `item()` is the number, from 0, of the row among those given to that call of
  `rows`, `appendRows` or `replaceRows`. The diagnostic says what was refused.
  `stop()` is null when the session did not stop at a call of `build` (when a
  fault is found while the workbook is saved, for example), and
  `item()` is null when it did not stop at a row, so check both for null.
- The result is successful when the engine's `ok` is true. A session that
  stopped, or whose workbook did not verify, fails with `diagnostics()` and no
  `error()`. `result.error()` is set when the host or the engine failed (`io`,
  `panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`). An input
  that cannot be read is an `io` error, but `build` is called: the session
  reads the input itself.
- `result.value()` is a `WriteOutput` (`workbook()`, `sheets()`,
  `stylesPart()`, `carriedDiagnostics()`, `stop()`), also when the result
  failed. It is null only when the session could not be started (`build` is
  then not called) or the package got no result it could read.
- An `Error`, such as `OutOfMemoryError`, thrown by a method of the session can
  leave none, some or all of its op written. Do not catch it and go on: let it
  leave `build`, and run the whole write again from the start. If `build` does
  catch it and go on, and the package cannot tell which ops the engine took,
  nothing is saved: `stopped()` returns true, and the other methods of the
  session, and the `Writer`'s call when `build` returns, throw
  `IllegalStateException`, whose cause is the `Error`.

## The engine's version

```java
import io.github.kengos.xlsxgraft.Engine;

Result<String> result = Engine.version();
if (result.success()) {
  System.out.println(result.value());
} else {
  for (Diagnostic d : result.diagnostics()) {
    System.err.println(d.code() + ": " + d.message());
  }
}
```

Calls return an `io.github.kengos.xlsxgraft.Result<T>` rather than throwing.
What throws is a missing engine library
(`io.github.kengos.xlsxgraft.LibraryNotFoundException`), a policy the engine
does not take (`PolicyInvalidException`, from `new Verifier(policy)` and
`new Writer(policy)`), a book or a write session used after it is closed
(`IllegalStateException`), a write session that an `Error` interrupted
(`IllegalStateException`, whose cause is the `Error`), what your own `build`
throws, and a call made wrongly (`NullPointerException`,
`IllegalArgumentException`, such as for an index below 0 or for a cell or a row
the writer does not take, `IllegalStateException` for a result read before the book is closed or
rows iterated twice).

## Where the engine library comes from

The package never downloads anything. It loads the first of:

1. the path in `XLSX_GRAFT_LIBRARY` (an empty value counts as unset)
2. the `library` argument, as in `Engine.version("/path/to/libxlsx_graft_capi.so")`
   or `XlsxReader.open(path, "/path/to/libxlsx_graft_capi.so")`
3. the library in `native/<os>-<arch>/` on the classpath, such as
   `native/linux-x86-64/` (the directory JNA names for the platform). The
   `xlsx-graft` jar carries none: add the jar of the platform you run on, with
   its classifier (`linux-x86-64`, `linux-aarch64`, `darwin-aarch64`,
   `darwin-x86-64`, `win32-x86-64`)

The libraries are built for Linux with glibc 2.36 or newer, macOS and Windows
x64; on Alpine (musl) the library is found and fails to load, and the error says
so.

Java 8 or newer. One dependency, JNA. On Java 24 and later, JNA's loading of
a native library prints a warning unless the application runs with
`--enable-native-access=ALL-UNNAMED`. The Maven coordinates are
`io.github.kengos:xlsx-graft`; nothing is published yet.

## Development

Everything runs in Docker through `make` at the repository root; you need no
JDK or Gradle installed. See [docs/sdk.md](../../docs/sdk.md).

```sh
make sdk:verify:jvm
```

`make sdk:format:jvm` applies the formatter the gate checks.
