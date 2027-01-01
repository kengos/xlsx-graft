# xlsx-graft (PHP)

PHP bindings for [xlsx-graft](https://github.com/kengos/xlsx-graft), an
engine that reads, verifies, creates and edits xlsx workbooks. The engine is
its CLI, `xlsx-graft`, which the package runs as a subprocess.

## Reading a sheet's rows

```php
use XlsxGraft\Book;
use XlsxGraft\XlsxReader;

$result = XlsxReader::open('book.xlsx', function (Book $book): void {
    foreach ($book->sheets() as $sheet) {
        echo "{$sheet->index} {$sheet->name} ({$sheet->kind->value}, {$sheet->state->value})\n";
    }
    foreach ($book->sheet('Data')->rows() as $row) {
        echo $row->number, ': ', json_encode($row->values), "\n";
    }
}, timezone: 'Asia/Tokyo');
if ($result->error !== null) {
    fwrite(STDERR, "{$result->error->code}: {$result->error->message}\n");
}
foreach ($result->diagnostics as $d) {
    fwrite(STDERR, "{$d->severity} {$d->code}: {$d->message}\n");
}
```

- `timezone` (a name or a `DateTimeZone`) and `cli` (the CLI's path) may
  be left out.
- `XlsxReader::openBytes($bytes, ...)` reads a workbook from its bytes,
  written to a temporary file of the book's own, in a directory of its own
  that only your user may enter, the file and its directory removed when it
  closes. On Windows PHP's `mkdir` ignores its mode, and the directory takes
  the access list of PHP's temporary directory (`sys_get_temp_dir()`, the
  user's `%TEMP%` by default). When the bytes cannot be written, the result
  fails with `io` and the callback is not called; so does a path given to
  `open` that is empty or holds a NUL, with `invalid_arg`.
- `$book->sheet()` takes a name (letter case aside) or an index (from 0,
  hidden sheets and chartsheets counted); the first sheet when given
  neither. To look for a sheet, look in `$book->sheets()`: a sheet asked
  for and refused fails the result.
- `rows()` is a generator that reads one row at a time, as the CLI prints
  it. Only the rows the sheet writes come, each with its number from 1 and
  its values from column A, `null` where a column has none. Stopping early
  (a `break`) ends the CLI, and is no failure; a run stopped early reports
  no diagnostics.
- The book and its rows are closed when the callback returns, however it
  returns. Using them after throws a `ClosedException`. An exception your
  callback throws is yours: it comes out of `open`, the book closed first.
- A process forked in the callback may call `sheets()` and `rows()` itself. It
  cannot go on with rows that the process it was forked from began to read: the
  next one throws a `ClosedException`. The same holds for a call during whose
  wait for the CLI a signal handler forks. End the forked process with `exit()`.
  With `openBytes`, wait for it in the callback: the temporary file is removed
  when the callback of the process that called `openBytes` returns.
- `$result->value` is the callback's value on success only. To keep the
  rows read before a problem stopped the reading, collect them in a
  variable outside the callback.
- The result is successful when nothing stopped the call and no diagnostic
  is an error, as `xlsx-graft read`'s `ok`. Nothing leaves your callback
  early: a sheet refused reads no rows (an unreadable workbook lists no
  sheets), and `$result->error->code` says why (`sheet_not_found`,
  `sheet_ambiguous`, `sheet_not_worksheet`, `sheet_unreadable`,
  `workbook_unreadable`, `exit_status` when the CLI failed, a file that
  cannot be opened among them, ...). A problem inside the sheet stops its
  rows; its diagnostic says what and where.
- Each `sheets()` and each sheet's `rows()` runs the CLI, which opens the
  file again: a file changed in between is read as it is then. The
  problems of opening it, which each run finds again, are kept once.
  A row value this package cannot give (`datetime_unrepresentable`,
  `unknown_value`) stops that run too, so it reports none of them.

| Cell | PHP |
| --- | --- |
| empty | `null` |
| string | `string` |
| number | `float` |
| boolean | `true` / `false` |
| date | `XlsxGraft\CalendarDate` (`year` 1 to 9999, `month` from 1, `day`) |
| time of day | `XlsxGraft\TimeOfDay` (`hour`, `minute`, `second`, `millisecond`) |
| date-time | `DateTimeImmutable`, the wall-clock time in `timezone` (UTC by default) |
| elapsed time | `float` of seconds, not wrapped at a day |
| error | `XlsxGraft\CellError` (`text`, such as `"#N/A"`) |

A workbook's dates and times are wall-clock times with no zone, so a
date-time is placed in `timezone`. One the zone cannot place, as one
daylight saving skips or has twice, stops the read with
`datetime_unrepresentable`, where PHP would move it without a word. A date
alone and a time of day are not `DateTimeImmutable`s, which would put them
at a midnight or on a day the workbook never gave; `(string)` of either is
its ISO 8601 form (`2024-01-31`, `18:00:00.000`). Making either with a part
outside its range, as February 30 or an hour 24, throws an
`InvalidArgumentException`. An elapsed time is seconds rather than a
`DateInterval`, which cannot be compared and leaves 26 hours as 26 hours or
as a day and 2 to the reader.

There is no timeout: stop taking rows to stop a read, which ends the CLI.
PHP's `max_execution_time` does not count the time spent waiting for the
CLI, except on Windows.

## Messages and their `detail`

A `Diagnostic`'s `message` is one short line. When it quotes a path, a sheet
name you gave, a time zone's name, the operating system's words or the CLI's
stderr and cuts the text or takes a character from it, `detail` is the same
message with the text whole, line feeds and control characters included;
otherwise `detail` is `null`. So `$d->detail ?? $d->message` is all there is to
show:

```php
if ($result->error !== null) {
    // As JSON, so that a line feed or a control character in it is written as an escape.
    $said = json_encode($result->error->detail ?? $result->error->message, JSON_UNESCAPED_SLASHES);
    fwrite(STDERR, "{$result->error->code}: {$said}\n");
}
```

Log `message`: it is one line. `detail` keeps line breaks and control
characters, so escape it before you write it to a log or a terminal.

- `detail` is always valid UTF-8, and as long as what you passed or, for
  `exit_status`, what the CLI wrote to stderr.
- A file that `XlsxReader::open` cannot open is an `exit_status`: with a long
  path, the reason may be in `detail` alone. So it is for a temporary file that
  cannot be written (`io`) in a folder with a long path.
- What a message quotes from the workbook or from the CLI's output stays cut,
  with no `detail` (`sheet_not_worksheet`, `unknown_value`, and
  `invalid_output`, output this package cannot read).
- The engine's diagnostics in `$result->diagnostics` have none. The `detail` in
  the `args` of some is another thing: a text of the workbook, cut short.
  `XlsxGraft::version()` has its failure in `diagnostics` rather than in
  `error`, and that one is this package's own, so it can have a `detail`.

## Verifying a workbook

```php
use XlsxGraft\Verifier;

$verifier = new Verifier(policy: ['max_formula_bytes' => 32768]);
$result = $verifier->verify('book.xlsx', targets: ['excel >= 2016'], allowParts: ['macro']);
if ($result->failed()) {
    echo "not verified\n";
}
if ($result->error !== null) {
    fwrite(STDERR, "{$result->error->code}: {$result->error->message}\n");
}
foreach ($result->diagnostics as $d) {
    fwrite(STDERR, "{$d->severity} {$d->code}: {$d->message}\n");
}
```

- `new Verifier(policy: ..., cli: ...)` takes the host's policy, an array of
  the engine's limits, `fail_on`, `deny_scheduled` and `forbid`. Keys are
  snake_case or camelCase, in the arrays inside it too (they are written as
  camelCase); the values are not changed. An empty array is the empty
  policy, and so is leaving it out. The policy is written as JSON when the
  verifier is made, so changing your array afterwards changes nothing, and
  is not checked then: a policy the engine does not take is found by the
  first `verify()`, as `policy_invalid` diagnostics. A policy that cannot be
  written as JSON (INF, NAN, a string that is not UTF-8), or that has two
  keys of one array that are the same in camelCase, throws an
  `InvalidArgumentException`. The CLI is found when the verifier is made
  (`CliNotFoundException`), as [below](#where-the-engine-cli-comes-from).
- `verify($path, ...)` and `verifyBytes($data, ...)` take the caller's rules
  as named arguments, each left out when not needed. Four are arrays of
  strings: `targets` (the versions the workbook must run in), `bestEffort`
  (the versions it should run in; a problem with one is a warning), `allowFunctions` and
  `allowParts` (what the engine refuses by default, to let through); a value
  in one that is not a string throws an `InvalidArgumentException`. `failOn`
  is a string: `'warn'` to fail on a warning too.
- The result is successful when the engine says the workbook is ok, and has
  no value. Its diagnostics are the engine's, each with `decidedBy` and
  `fix` when the engine gives them. `error` is set when a file cannot be
  read (`io`, a workbook that is not there or a temporary file that cannot
  be written) and when the CLI fails (`exit_status`, `invalid_output`); a
  fault of the rules (`rules_invalid`, `target_invalid`) or of the policy
  (`policy_invalid`) is a diagnostic, with no `error`. An empty path,
  or a path or a rule holding a NUL, is `invalid_arg`, and the CLI is not run.
  With `failOn: 'warn'` (or the policy's `fail_on`) a result fails on a warning
  alone.
- This package does not check a rule's value: a `failOn` that is not `error`
  or `warn`, or a value that is not UTF-8, is refused by the CLI, and the
  result is an `exit_status` error quoting its message.
- There is no timeout: PHP's `max_execution_time` does not count the time
  spent waiting for the CLI, except on Windows.
- The CLI reads a path, so each `verify()` writes the policy to a temporary
  file, and `verifyBytes()` the bytes too, each in a directory of its own
  that only your user may enter, the file and its directory removed when the
  call ends, however it ends. On Windows PHP's `mkdir` ignores its mode, and
  each directory takes the access list of PHP's temporary directory
  (`sys_get_temp_dir()`, the user's `%TEMP%` by default).

## Viewing a workbook

```php
use XlsxGraft\Viewer;

$viewer = new Viewer();
$tree = $viewer->tree('book.xlsx')->value;
foreach ($tree?->parts ?? [] as $part) {
    echo "{$part->name} {$part->contentType}\n";
}

$result = $viewer->describeSheet('book.xlsx', sheet: 'Data', range: 'A1:H50', maxRows: 20);
if ($result->value?->sheet !== null) {
    echo "{$result->value->sheet->name}: {$result->value->shown}\n";
}
foreach ($result->value?->rows ?? [] as $row) {
    foreach ($row->cells as $cell) {
        echo "{$cell->ref} ", var_export($cell->value, true), "\n";
    }
}
if ($result->error !== null) {
    fwrite(STDERR, "{$result->error->code}: {$result->error->message}\n");
}
```

- `new Viewer(cli: ...)` finds the CLI when it is made (`CliNotFoundException`),
  as [below](#where-the-engine-cli-comes-from). A viewer takes no policy: the
  limits are the CLI's defaults. It does not change once it is made.
- `tree($path)` lists the parts of a workbook and the relationships between
  them (the engine's `tree`); `describeSheet($path, ...)` shows the cells of
  one sheet (`describe-sheet`). `treeBytes($data)` and
  `describeSheetBytes($data, ...)` take the workbook's bytes.
- `describeSheet` takes four values, each left out when not needed: `sheet`
  (a name, or an index from 0 when it is an int; the first sheet without it),
  `range` (an A1 range such as `'A1:H50'`), `maxRows` (1 to 10000, 100
  without it) and `maxColumns` (1 to 1000, 30 without it). A value that is
  not given is not passed to the CLI. This package checks a value only for a
  NUL, and the path also for being empty (`invalid_arg`); the CLI judges the
  rest: a value it refuses (`range: 'nope'`, `maxRows: 0`, a negative `sheet`)
  throws an `InvalidArgumentException` with the CLI's message, which names the
  CLI's option (`--range`, `--max-rows`).
- The value is a `Tree` or a `Grid`, with one attribute for each key of the
  engine's JSON, named as the key is (`relationshipsKnown`; see `Tree`,
  `TreePart`, `TreeRelationship`, `TreeTarget`, `Grid`, `GridTruncated`,
  `GridRow` and `GridCell`). A cell's `value` is a `string` (also for a
  date, a time, a date-time and an error), a `bool`, an `int` for a number
  written as an integer that fits in PHP's `int`, or a `float` for any other
  number. A sheet's kind and state are the `SheetKind` and `SheetState` of `SheetInfo`, `Unknown`
  for text the package does not know. Names and text are made for display
  (control characters removed, long text cut), so they are not exact; read
  the rows with `XlsxReader` for exact values.
- The result is successful when the engine's `ok` is true, and its `value` is
  set also when it is not: a workbook with errors gives what could be read,
  a sheet that is not found (`error->code` `sheet_not_found`) gives a `Grid`
  whose `sheet` is `null`. `value` is `null` only when no result was got:
  `error` is `exit_status` or `invalid_output` (the CLI failed), `invalid_arg`
  (the path is empty, or a path, a sheet name or a range holds a NUL; the CLI
  is not run), or `io` for a temporary file that cannot be written. A file
  that cannot be opened is an `io` `error` with a value.
- The CLI reads a path, so `treeBytes()` and `describeSheetBytes()` write the
  bytes to a temporary file in a new directory made for the call, which only the user that runs PHP
  may enter, removed when the call ends, however it ends (as `verifyBytes()`
  does). A path that is not UTF-8 is passed to the CLI as it is.

## Writing a workbook

```php
use XlsxGraft\CalendarDate;
use XlsxGraft\Cell;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

$writer = new Writer();
$result = $writer->create('out.xlsx', function (WriteSession $book): void {
    $book->style('Head', font: ['bold' => true]);
    $book->style('Day', numberFormat: 'yyyy/mm/dd');
    $book->addSheet('Report');
    $book->rows('Report', [
        [Cell::string('Item', 'Head'), Cell::string('Day', 'Head'), Cell::string('Total', 'Head')],
        ['a', new CalendarDate(2026, 1, 15), 1],
        ['b', new CalendarDate(2026, 1, 16), 2],
    ], columns: [[], ['style' => 'Day']]);
    $book->cell('Report', 'C4', Cell::formula('SUM(C2:C3)', 3), style: 'Head');
    $book->columnWidth('Report', 'B', 12);
    $book->freezePanes('Report', rows: 1);
}, default: ['font' => ['name' => 'Yu Gothic', 'size' => 11], 'row_height' => 20], modified: new \DateTimeImmutable());
echo $result->success ? 'saved' : 'not saved', "\n";
foreach ($result->diagnostics as $d) {
    fwrite(STDERR, "{$d->severity} {$d->code}: {$d->message}\n");
}
if ($result->error !== null) {
    fwrite(STDERR, "{$result->error->code}: {$result->error->message}\n");
}
```

`create` calls the function given after the path, `$build`, with a session
(`$book`). When `$build` returns, the package saves the workbook. The examples
below go on from this one: they use its `$writer` and its `use` lines.

Editing a workbook that exists writes the changed workbook to another file:

```php
$edited = $writer->open('out.xlsx', 'edited.xlsx', function (WriteSession $book): void {
    $book->style('Total', numberFormat: '#,##0');
    $book->cell('Report', 'C2', 4200);
    $book->styleCell('Report', 'C4', 'Total');
}, modified: new \DateTimeImmutable());
```

`cell` writes the value and keeps the format the cell had. `styleCell` writes
the style alone and keeps the cell's value, in this example the formula in C4.
A style is laid over the format the cell had: what the style does not give,
such as a border, stays.

To write many rows, give them as a generator. Here each line of `items.csv` is
like `a,1`, with no empty line:

```php
function items(): \Generator
{
    $file = fopen('items.csv', 'r') ?: throw new \RuntimeException('items.csv cannot be opened');
    try {
        while (($line = fgetcsv($file, escape: '')) !== false) {
            [$item, $count] = $line;
            yield [$item, (int) $count];
        }
    } finally {
        fclose($file);
    }
}

$imported = $writer->create('imported.xlsx', function (WriteSession $book): void {
    $book->addSheet('Items');
    $book->rows('Items', items());
});
```

`fgetcsv` gives every value as a string, so the numbers are converted. Without
`escape: ''`, PHP 8.4 and newer report a deprecation.

When the engine does not take a value, no file is written, and the result says
which call and which row it was:

```php
$days = ['2026-01-15', '2026/01/16'];
$refused = $writer->create('refused.xlsx', function (WriteSession $book) use ($days): void {
    $book->addSheet('Days');
    $book->rows('Days', array_map(fn(string $day): array => [$day], $days), columns: [['type' => 'date']]);
});
foreach ($refused->diagnostics as $d) {
    fwrite(STDERR, "{$d->severity} {$d->code}: {$d->message}\n");
}
$stop = $refused->value?->stop;
if ($stop !== null) {
    fwrite(STDERR, "stopped at call {$stop->call}\n");
    if ($stop->item !== null) {
        fwrite(STDERR, "the row of {$days[$stop->item]}\n");
    }
}
```

It prints the diagnostic, `stopped at call 1` (calls are counted from 0, and
`addSheet` is call 0) and `the row of 2026/01/16`.

A table, a link and a note:

```php
$linked = $writer->create('linked.xlsx', function (WriteSession $book): void {
    $book->addSheet('Sales');
    $book->addTable('Sales', 'Sales', 'A1', ['Item', 'Amount']);
    $book->rows('Sales', [['tea', 3], ['coffee', 5]]);
    $book->hyperlink('Sales', 'A2', url: 'https://example.com/tea', tooltip: 'About tea');
    $book->note('Sales', 'B2', 'Check the amounts', author: 'Kim');
});
```

### Starting and ending a session

- `new Writer(policy: ..., cli: ...)` takes the host's policy, as `Verifier`
  does, and the CLI's path, both optional. It throws only for a policy that
  cannot be written as JSON or that has two keys that are the same in
  camelCase (`InvalidArgumentException`), and when no CLI is found
  (`CliNotFoundException`). A policy the engine does not take is found by the
  first call: `$build` is called, and the result fails with `policy_invalid`
  diagnostics. A writer does not change once it is made.
- A writer has these methods. Give what comes after `$build` by name; each of
  those arguments may be left out:

  ```text
  create($output, $build, default:, created:, modified:, <rules>)
  createBytes($build, default:, created:, modified:, <rules>)
  open($input, $output, $build, modified:, <rules>)
  openBytes($data, $build, modified:, <rules>)

  <rules>: targets:, bestEffort:, allowFunctions:, allowParts:, failOn:
  ```

  `$input` and `$output` are paths, and may be the same one. The `Bytes`
  methods return the workbook in memory, `$result->value->workbook`, a
  `string`, which is `null` when the result failed. For `create` and `open` it
  is always `null`. The `$data` of `openBytes` is the bytes of the workbook to
  edit. `open` and `openBytes` have no `default:` and no `created:`: giving one
  is PHP's own `Error`.
  - `default` is an array with the `font` (`name` and `size`) and the
    `row_height` of a new workbook.
  - `created` and `modified` are the dates written to the workbook, each a
    `DateTimeInterface`, converted to UTC and cut to the second. For a new
    workbook, when you give one of the two, the other is the same. Without them
    the engine writes no date, so the same ops make the same bytes, with one
    exception: a sheet protected with a password gets a random salt unless you
    give the `salt` too.
  - The rules are those of [`verify`](#verifying-a-workbook).
- When `$build` returns, also with a `return` from the middle of it, the engine
  verifies the workbook and then writes it, replacing the file at `$output`
  whole. When the result fails, the file at `$output` stays as it was. The value
  `$build` returns is not used. The session has no `save` or `close`.
- To give up a session, throw: a `return` saves. What is saved:

  | In `$build` | Workbook | The call |
  | --- | --- | --- |
  | it returns | saved, if it verifies | returns the result |
  | it throws | not saved | throws the same exception, not wrapped |
  | it catches an exception and returns | saved with the ops written before and after the exception | returns the result |
  | the engine refused an op | not saved | returns a result that is not successful |
  | it has a `yield`, or returns an object with a `then` method (a promise) | not saved | throws an `InvalidArgumentException` |
  | it calls `exit()` | not saved | does not return; the temporary files are removed |
  | PHP ends with a fatal error | not saved | does not return; a temporary folder may stay |

- A path that is empty or holds a NUL is an `invalid_arg` error of the result,
  and `$build` is not called. A workbook to open that is not there or cannot be
  read is an `io` error, and `$build` **is** called all the same, unlike the
  callback of `XlsxReader::open`: the session reads the workbook itself.
- A session used after `$build` ended throws a `ClosedException`.
- Only the process that made a session uses it. A process forked in `$build`
  cannot: each method throws a `ClosedException` there, and so does the writer's
  call when `$build` returns. End it with `exit()` in `$build`. The call of the
  parent waits until it has left `$build`. The same holds for a process that a
  signal handler forks at any time before the CLI has saved, also once `$build`
  has returned: end it with `exit()` in the handler.
- There is no timeout: PHP's `max_execution_time` does not count the time spent
  waiting for the CLI, except on Windows.
- The policy, and the workbooks of `createBytes` and `openBytes`, are written to
  a temporary folder that only your user may enter, removed when the call ends.
  On Windows the folder takes the access list of PHP's temporary directory.
- An exception that a signal handler (`pcntl`) throws while the package sends
  ops ends the session with nothing saved. When `$build` catches it, each later
  op and the writer's call throw a `ClosedException`. One that comes while the
  package waits for the CLI to save is thrown once the CLI has ended, and the
  workbook may then be saved, whole. A signal handler must not write ops.

### The methods of a session

- There is one method for each op except `create`, `open` and `save`, which the
  package sends itself. An argument in brackets may be left out; give it by
  name:

  ```text
  addSheet($name, [position:])                 cell($sheet, $at, $value, [style:, replaceFormat:])
  renameSheet($sheet, $name)                   styleCell($sheet, $at, $style, [replaceFormat:])
  deleteSheet($sheet)                          merge($sheet, $range, [clearValues:])
  moveSheet($sheet, $position)                 unmerge($sheet, $range)
  setSheetState($sheet, $state)                columnWidth($sheet, $columns, $width)
  activateSheet($sheet)                        rowHeight($sheet, $row, $height)
  setDefinedName($name, $formula, [scope:])    freezePanes($sheet, [rows:, columns:])
  removeDefinedName($name, [scope:])           unprotectSheet($sheet)
  rows($sheet, $rows, [columns:])              rawOp($op)
  appendRows($sheet, $rows, [columns:])        stopped()
  replaceRows($sheet, $rows, [columns:])
  style($name, [font:, fill:, border:, numberFormat:, alignment:, protection:])
  protectSheet($sheet, [password:, salt:, spinCount:, allow:])
  autoFilter($sheet, $range)
  addTable($sheet, $name, $at, $columns, [lastRow:, tableStyle:, filterButtons:])
  hyperlink($sheet, $range, [url:, target:, definedName:, tooltip:])
  note($sheet, $at, $text, [author:])
  ```

  The reference pages
  [write-ops-workbook](../../engine/reference/pages/write-ops-workbook.md),
  [write-ops-content](../../engine/reference/pages/write-ops-content.md),
  [write-ops-tables](../../engine/reference/pages/write-ops-tables.md) and
  [write-ops-links](../../engine/reference/pages/write-ops-links.md)
  describe each op. `$sheet` is the name of a sheet, the new one after
  `renameSheet`. A position is counted from 1, and `$state` is `'visible'`,
  `'hidden'` or `'veryHidden'`. `activateSheet` chooses the sheet Excel shows
  when it opens the workbook. `$columns` of `columnWidth` is `'B'` or `'B:D'`
  and its `$width` is in characters; a height is in points. A `replaceFormat` of
  `true` gives the cell the format of the style alone, not laid over its own.
- The string keys of an array may be snake_case or camelCase (`wrap_text` or
  `wrapText`); two of one array that are the same in camelCase throw an
  `InvalidArgumentException`. An op that has no method is written with `rawOp`,
  an array with the engine's names as they are: it renames no key. It refuses
  the op `save` with an `InvalidArgumentException` and sends nothing of it: the
  writer saves when `build` returns.
- Call `addTable` before the rows of the table on a sheet the session added. A
  `tableStyle` of `'none'` is no style, left out it is `TableStyleMedium2`, and
  without `lastRow` the table ends at the last row the sheet has when the
  workbook is saved, whatever its columns, and at least at the row below the
  header: give it when something else is below the table. A `lastRow` that is
  given is at least the row below the header row. An `autoFilter` of `null`
  removes the filter. `hyperlink` adds a link to a cell or a range, or replaces
  the link of the same range; it takes one of `url`, `target`
  (`['sheet' => ..., 'range' => ...]`, the range optional) and `definedName`,
  and writes no text and no format. A link that shares a cell with another and
  has not the same range is refused when the workbook is saved
  (`hyperlink_overlap`). `note` replaces the note of the cell.
- For an argument that may be left out, `null` is the same as leaving it out,
  and an empty array is sent. The `null` of `cell`'s `$value`, `columnWidth`'s
  `$width`, `rowHeight`'s `$height` and `autoFilter`'s `$range` is sent, and
  removes the value, the width, the height or the filter. A `null` inside an
  array is sent too, and the engine refuses it for a key of a style, of `allow`,
  of `target` or of a column, and for the `row` or the `height` of a row: leave
  out a key that has no value.
- **To write a style alone, call `styleCell`**: `cell` with a `null` value
  empties the cell. PHP reads an array key that does not exist as `null`, with
  only a warning, so a misspelled key empties a cell, or leaves a column empty.
- Refused on a sheet the session added: `appendRows`, `replaceRows`, `unmerge`,
  `rowHeight` (give the row its `height` instead, see [Rows](#rows)),
  `unprotectSheet`, a `clearValues` or a `replaceFormat` of `true`, a `null`
  width, and `cell` with a `null` value and no style. Refused on a sheet the
  opened workbook had: `rows`.
- The package does not check what a value means; the engine does, and stops the
  session for one it does not take.
- `style` declares a style, once and before a cell or a column uses its name.
  The name is for this session only: a session that opens the workbook later
  declares its styles again. `numberFormat` is the format code, and the others
  are arrays with these keys. A color is `'#RRGGBB'` or
  `['theme' => 4, 'tint' => 0.4]`, and a fill needs its `pattern` (for a fill of
  one color, `'solid'` with the color as `foreground`):

  ```text
  font:       name, size, bold, italic, strike, underline ('single', ...), color, vertical_align
  fill:       pattern ('solid', ...), foreground, background
  border:     left, right, top, bottom, diagonal (each ['style' => 'thin', 'color' => ...]),
              diagonal_up, diagonal_down
  alignment:  horizontal ('center', ...), vertical, wrap_text, shrink_to_fit, indent, text_rotation
  protection: locked, hidden (both matter only on a protected sheet)
  ```

- `protectSheet($sheet)` protects a sheet against changes, without a password.
  With one, the workbook is not encrypted: anyone can still read it. `salt` (16
  bytes in base64) and `spinCount` set how the password's hash is made (give
  them only with a `password`; the engine chooses one that is left out).
  `allow` is what the protected sheet still allows, such as
  `['format_columns' => true]`. Its keys, each a boolean, are
  `select_locked_cells`, `select_unlocked_cells`, `format_cells`,
  `format_columns`, `format_rows`, `insert_columns`, `insert_rows`,
  `insert_hyperlinks`, `delete_columns`, `delete_rows`, `sort`, `auto_filter`,
  `pivot_tables`, `edit_objects` and `edit_scenarios`. The first two are `true`
  when left out, the others `false`.

### Rows

- `rows` writes to a sheet the session added; `appendRows` and `replaceRows`
  write to a sheet the opened workbook had, after its last row or in place of
  its rows.
- The rows are an array or another `iterable`, such as a generator. The package
  reads them one at a time and sends them as one or more ops, so the memory it
  uses does not grow with the number of rows.
- **Give the rows of a sheet in few calls, not one call for each row**: each
  call waits for the engine. A policy with a small `max_ops_line_bytes` makes
  the row methods slow too.
- A row is a list array of cells from column A, or an array with the key
  `cells` and, if wanted, `row` (its number, from 1) and `height` (in points):
  `['row' => 5, 'height' => 30, 'cells' => ['a', 1]]`. One row alone is
  `[$row]`.
- A list array has the keys 0, 1, 2 and so on, in that order. Any other array
  without `cells` throws an `InvalidArgumentException`:
  - A row with string keys, such as a database record: give
    `array_values($record)`, or, when the order of the columns matters,
    `[$record['id'], $record['name']]`. With PDO, fetch with
    `PDO::FETCH_NUM`; `$pdo->query($sql, PDO::FETCH_NUM)` can be given as the
    rows.
  - A row with a key missing, as `array_filter` leaves it: put `null` where a
    cell is empty. `array_values` would move the cells to other columns.
- A row that `XlsxReader` read is written as `$row->values`, or as
  `['row' => $row->number, 'cells' => $row->values]` to keep the empty rows
  between the rows.
- On a sheet the session added, write from the top down: a row, or a `cell`,
  must be below the last row written (`row_out_of_order`, `cell_behind_rows`).
  Only a row that `cell` began can go on, from left to right, with more calls of
  `cell`.
- A row without a number is written below the row before it, also when that row
  was written by an earlier call. The first row of `appendRows` goes below the
  last row the workbook stores for the sheet, which may be a row that has only a
  format or a height, and below the rows that earlier calls of the session
  wrote.
- A session writes rows to at most 8 sheets (`sheets_with_rows_too_many`). A
  sheet the session added counts once it has a row or a cell; a sheet the opened
  workbook had counts for `appendRows` and `replaceRows`, not for `cell`.
- On a sheet the opened workbook had, once `appendRows` has written a row, a
  `cell` must be above the first row it wrote (`row_in_appended_rows`): give a
  row of totals below the rows as the last row of `appendRows`. Do not use
  `replaceRows` on the same sheet as `cell`, `styleCell`, `appendRows`,
  `rowHeight` or a `merge` that clears values: the engine refuses them after
  `replaceRows` (`rows_replaced`), and `replaceRows` after them (`rows_edited`).
- `columns` is a list array with an array for each column from A, `[]` for one
  that declares nothing, with the optional keys `type` and `style`. It holds for
  every row of that call, a header too, and for no other call. The `style` is
  that of the column's cells that the rows write without a style of their own.
- The `type` of a column says how a plain value is read. Without one, a string
  is a string, a number a number and a boolean a boolean; with `'date'`, the
  string `'2026-01-15'` is a date, and one that names no day, such as
  `'2026-02-30'`, is refused. The types are in the reference page
  [rows-json](../../engine/reference/pages/rows-json.md). A `CalendarDate` and
  a cell made with `Cell::string` keep their own type in any column, so write
  the header of a `'date'` column with `Cell::string('Day')`: a plain string
  there is read as a date and refused.
- For values that a database or a CSV file gives as strings:
  - No column turns the text of a number into a number: without a type it stays
    a string, and a `'number'` column refuses it. Convert it with `(int)` or
    `(float)`. They read only the number a text starts with: `'1,234'` becomes
    1, and an empty text, or one that starts with no number, becomes 0. Remove
    the separators, and check the text first (`is_numeric($text)`).
  - A `'datetime'` column does not take `'2026-01-15 18:30:00'`. Give
    `new \DateTimeImmutable($text, new \DateTimeZone('UTC'))`. The zone is not
    written, and in UTC PHP moves no time, as it does one that daylight saving
    skips in another zone. Write `null` for an empty text or a `null`: PHP makes
    the current time of either.
  - A string must be UTF-8, or the call throws an `InvalidArgumentException`.
    Convert another encoding first, as with
    `mb_convert_encoding($text, 'UTF-8', 'SJIS-win')` (the `mbstring`
    extension).
- When a cell is refused with an exception in the middle of the rows, or the
  generator throws, some rows before it may have been sent already. A `$build`
  that catches the exception and goes on saves those rows, so let the exception
  leave `$build` unless you want a workbook with part of the rows.
- A generator can be given once: PHP throws an exception when it is read again.
  When the engine stops the session, no more rows are read, and the `finally` of
  the generator runs, unless your code still holds the generator.

### Cells

| PHP | Cell |
| --- | --- |
| `null` | a row writes no cell; `cell` empties the cell of a sheet the opened workbook had, and keeps its format |
| `string`, `bool`, `int`, `float` | the value, read by the column's type |
| `XlsxGraft\CalendarDate` | date |
| `XlsxGraft\TimeOfDay` | time of day |
| `DateTimeInterface` | date-time, the wall-clock time in the value's own zone, cut to the millisecond |
| `XlsxGraft\CellError` | error (one that `XlsxReader` read; write a new one with `Cell::error('#N/A')`) |
| an array with string keys | a cell with a tag, as the functions of `Cell` make |

- Any other value throws an `InvalidArgumentException` whose message says where
  it is. Give an enum's `->value`, and `(string)` of an object that has a text.
  NAN and INF are refused too.
- **Give a date or a time a style with a number format**, such as
  `'yyyy/mm/dd hh:mm'`, or `'[h]:mm:ss'` for an elapsed time. In a row, give it
  to the column, as the first example does, or write the one cell as text with
  `Cell::date('2026-01-15', 'Day')`. With `cell`, give it as `style: 'Day'`. A
  workbook stores a date as a number: without such a format Excel shows the
  number, and `XlsxReader` reads it as a `float`.
- A `DateTimeInterface` is **not** converted to UTC, unlike `created` and
  `modified`: 15:00 in Tokyo is written as 15:00. To write it as the time of
  another zone, call `setTimezone` first. A date-time that `XlsxReader` read is
  written back as the same time. The year is from 1 to 9999. For a day alone,
  write a `CalendarDate`, and for a time alone `new TimeOfDay(18, 30, 0, 0)`
  (hour, minute, second, millisecond).
- An elapsed time is `Cell::duration('36:15:00')` or
  `Cell::durationSeconds($seconds)`. A `DateInterval` is refused, as it has no
  fixed length. The time between two date-times is
  `Cell::durationSeconds($end->getTimestamp() - $start->getTimestamp())`, or,
  with the milliseconds, that number plus
  `((int) $end->format('v') - (int) $start->format('v')) / 1000`. A negative one is refused. `XlsxReader` reads an elapsed time as a `float` of
  seconds, so writing `$row->values` back makes it a plain number: write that
  column with `Cell::durationSeconds($value)`. The value read does not say that
  it was an elapsed time, so you must know which column holds one.
- The engine refuses an `int` past 2^53 (`inexact_integer`), as a cell cannot
  hold every such integer. Write a long identifier as a string, and do not
  convert one with `(int)`, which makes `PHP_INT_MAX` of a text past the range of
  an `int`, or with `(float)`, which rounds it.
- A string longer than 32,767 UTF-16 code units, the most a cell holds, is cut
  to that length. The result is still successful, with a `cell_truncated`
  warning in its `diagnostics`; `failOn: 'warn'` makes it fail.
- The functions of `Cell` make a cell that says its type, each with the name of
  a style as an optional last argument: `Cell::string`, `number`, `bool`,
  `date`, `time`, `datetime`, `duration`, `durationSeconds` and `error`.
  `Cell::value` makes one that is read by the column's type. `Cell::date`,
  `time`, `datetime` and `error` take text (`'2026-01-15'`, `'18:30:00'`,
  `'2026-01-15T18:30:00'`, `'#N/A'`), not an object. A style is given in the
  cell or as the `style:` of `cell`, not in both.
- `Cell::formula('SUM(C2:C3)', $result, array: ..., style: ...)` is a formula,
  written without the `=`: a plain string is never a formula. The optional
  `$result` is the value it was last calculated to, a string, a number or a
  boolean. Excel calculates the
  workbook when it opens it. Until Excel has saved it, `XlsxReader` reads the
  value a formula last had, also when the cells it uses were changed since, and
  `null` for a formula written without a `$result`.
- When `targets` or `bestEffort` names an application other than Excel, the
  engine writes no `$result`. In that case, when the session writes a formula, or
  a value to a sheet the opened workbook had, the engine also removes the values that the formulas of
  the opened workbook had. `XlsxReader` reads `null` for them until Excel has
  opened and saved the workbook.

### When a session stops, and the result

- The engine ends a session at its first op that is not valid or is refused.
  The reason is in `$result->diagnostics`, and no file is written. The methods
  then send nothing, so a `$build` that never calls `$book->stopped()` runs to
  its end, and the result is the same. A long `$build` can call it and return
  early; it first sends the ops written so far.
- `$result->value?->stop` says where: `call` is the number, from 0, of the
  method call on the session that the engine stopped at (every method counts,
  `style` and `rawOp` too, but not `stopped`), and `item` is the number, from 0,
  of the row among those given to that call of `rows`, `appendRows` or
  `replaceRows`, whatever their keys are: look it up in a list array. A call that threw an
  `InvalidArgumentException`, or an exception of its rows, counts; one that PHP
  refused itself (an argument missing, of a wrong type or of an unknown name)
  does not.
- `stop` is set only when the engine ended the session at an op that a call
  wrote, on reading that op. A result can fail with a `stop` of `null` (a fault
  in the policy, or one found while the workbook is saved, for example): the
  diagnostics, or `$result->error`, then say why. `item` is `null` for a call of
  any other method, and when the diagnostic points at none of the rows (a fault
  in `columns`, for example). As 0 is a row too, compare `item` with `null`.
- On Linux with memory pages larger than 4 KiB (some arm64 systems), the package
  may learn late that the session stopped: `stopped()` may answer `false` right
  after the op, more rows may be read, and `stop` may be `null`. The diagnostics
  are the same, and no file is written.
- The `location['line']` of a diagnostic is a line of what the package sent to
  the engine, not one of your rows or of your code: use `stop`.
- The result is successful when the engine says the workbook is ok. A session
  that stopped, or whose workbook did not verify, fails with `diagnostics` and
  no `error`, so look at `$result->success`, not at `$result->error` alone.
- `$result->value` is a `WriteOutput` (`workbook`, `sheets`, `stylesPart`,
  `carriedDiagnostics`, `stop`), also when the result failed. It is `null` only
  when a path is empty or holds a NUL (`invalid_arg`), when a temporary file
  cannot be written or read (`io`), and when the CLI gave no result
  (`exit_status`, `invalid_output`). So write `$result->value?->stop`.

## The engine's version

```php
use XlsxGraft\XlsxGraft;

$result = XlsxGraft::version();
if ($result->success) {
    echo $result->value, "\n";
} else {
    foreach ($result->diagnostics as $d) {
        fwrite(STDERR, "{$d->code}: {$d->message}\n");
    }
}
```

Calls return a `Result` rather than throwing. What throws, besides what your own
callback throws, is:

- `CliNotFoundException`: a CLI that is missing or cannot be run, a PHP that
  cannot start one included (`proc_open` disabled, or no temporary file for its
  stderr).
- `ClosedException`: a book or a write session used after its callback, a write
  session that an exception of a signal handler interrupted, and a write session
  or a read used in a process forked from the one that began it.
- `DateInvalidTimeZoneException`, PHP's own class: a `timezone` PHP does not
  know. `getPrevious()` is the exception PHP threw, with its whole message.
- `InvalidArgumentException`:
  - a `CalendarDate` or a `TimeOfDay` made with a part outside its range
  - a negative sheet index
  - a value given to `describeSheet` that the CLI refuses
  - a policy given to `Verifier` or `Writer` that cannot be written as JSON or
    has two keys that are the same in camelCase
  - a rule that is not a string and, for `Writer`, one that is not UTF-8
  - for `Writer`, a `created` or `modified` whose year in UTC is not from 1 to
    9999, a `default` that cannot be written as JSON or has two keys that are
    the same in camelCase, and a `$build` that has a `yield` or returns an
    object with a `then` method
  - in a write session, a row or a cell of a kind that
    [Rows](#rows) and [Cells](#cells) do not list, an argument that cannot be
    written as JSON or has two keys that are the same in camelCase, `$columns`
    that are not a list array (keys 0, 1, 2 and so on, in order), a cell array
    with the key `op`, `sheet` or `at`, and a style given both in a cell array
    and as the `style:` of `cell`

In an application that ignores SIGCHLD, or waits for its child processes
itself, PHP may be unable to read the exit status of the CLI. A call then
returns the result the CLI printed. When the CLI printed no whole result, the
call fails with `exit_status`, whose message says that the status could not be
read. A value that the CLI refuses in `describeSheet` is then such an
`exit_status` too, not an `InvalidArgumentException`; an application that waits
for its child processes itself can get either.

## Where the engine CLI comes from

The package never downloads anything. It runs the first of:

1. the path in `XLSX_GRAFT_CLI` (an empty value counts as unset)
2. the path passed, as in `XlsxGraft::version('/path/to/xlsx-graft')`
3. `xlsx-graft` (or `xlsx-graft.exe`) on `PATH`

A name with no directory in it, in `XLSX_GRAFT_CLI` or passed, is looked up
on `PATH` by the system.

On Linux the CLI of a release needs glibc 2.36 or newer; it does not run on
Alpine (musl).

Under PHP-FPM, whose pools clear the environment by default
(`clear_env = yes`), set `env[XLSX_GRAFT_CLI]` or `env[PATH]` in the pool, or
pass the path.

PHP 8.3 or newer, with `proc_open` enabled. No dependencies, and no
extension beyond what PHP builds in.

## Development

Everything runs in Docker through `make` at the repository root; you need no
PHP installed. See [docs/sdk.md](../../docs/sdk.md).

```sh
make sdk:verify:php
```
