# xlsx-graft (Node.js)

Node.js bindings for [xlsx-graft](https://github.com/kengos/xlsx-graft), an
engine that reads, verifies, creates and edits xlsx workbooks. The engine is a
Node.js addon (`xlsx_graft.node`) that links its C ABI in.

## Messages and `detail`

The `message` of a diagnostic, such as `result.error.message`, is one short
line. Where it quotes a path, a sheet name you gave, an error of the system or
of Node.js, or the name of a time zone in less than the whole of it, the
diagnostic's `detail` is the same sentence whole, line breaks and control
characters included. Otherwise `detail` is `null`, so this is the fullest there is:

```js
// As JSON, which escapes a line break and what a terminal would act on.
if (result.error) console.error(JSON.stringify(result.error.detail ?? result.error.message));
```

Log `message`: it is one line. `detail` keeps line breaks and control
characters, so escape it before you write it to a log or a terminal.

`detail` is as long as what it quotes, so bound it before you put it where
length matters. A name that comes from the workbook is never in it, and it is
`null` for a value of a type the package does not know and for a result that
cannot be read. It is always well-formed Unicode. A diagnostic of
`result.diagnostics` has none (`args.detail` of some codes is another thing: a
text of the workbook, cut short).

## Reading a sheet's rows

```js
import { XlsxReader } from 'xlsx-graft';

const result = XlsxReader.open('book.xlsx', { timezone: 'Asia/Tokyo' }, (book) => {
  for (const sheet of book.sheets()) {
    console.log(`${sheet.index} ${sheet.name} (${sheet.kind}, ${sheet.state})`);
  }
  for (const row of book.sheet('Data').rows()) {
    console.log(row.number, row.values);
  }
});
if (result.error) console.error(`${result.error.code}: ${result.error.message}`);
for (const d of result.diagnostics) console.error(`${d.severity} ${d.code}: ${d.message}`);
```

- `XlsxReader.openBytes(uint8Array, ...)` reads a workbook from its bytes,
  copied when called. `open` takes a path or a `file:` URL. The options
  (`timezone`, `addon`) may be left out: `XlsxReader.open(path, (book) => ...)`.
  A key that is not one of these throws a `TypeError` (`timzone` for
  `timezone`), and so do options that are not a plain object (a `Map`), before
  the workbook is opened.
- `book.sheet` takes a name (letter case aside) or an index (from 0, hidden
  sheets and chartsheets counted); the first sheet when given neither. To
  look for a sheet, look in `book.sheets()`: a sheet asked for and refused
  fails the result.
- `rows()` is a synchronous iterator that reads one row at a time. Only the
  rows the sheet writes come, each with its number from 1 and its values
  from column A, `null` where a column has none.
- The book and its rows are closed when the callback returns, however it
  returns. Using them after throws a `ClosedError`. An exception your
  callback throws is yours: it comes out of `open`, the book closed first.
  The callback must be synchronous: one that returns a promise throws a
  `TypeError`, the book already closed.
- `result.value` is the callback's value on success only. To keep the rows
  read before a problem stopped the reading, collect them in a variable
  outside the callback.
- The result is successful when nothing stopped the call and no diagnostic
  is an error, as `xlsx-graft read`'s `ok`. Nothing leaves your callback
  early: a sheet refused reads no rows (an unreadable workbook lists no
  sheets), and `result.error.code` says why (`sheet_not_found`,
  `sheet_ambiguous`, `sheet_not_worksheet`, `sheet_unreadable`,
  `workbook_unreadable`, `io`, ...). A file that cannot be opened does not
  call the callback. A problem inside the sheet stops its rows; its
  diagnostic says what and where.

| Cell | JavaScript |
| --- | --- |
| empty | `null` |
| string | `string` |
| number | `number` |
| boolean | `true` / `false` |
| date | `CalendarDate` (`year`, `month` from 1, `day`) |
| time of day | `TimeOfDay` (`hour`, `minute`, `second`, `millisecond`) |
| date-time | `Date`, the wall-clock time in `timezone` (UTC by default) |
| elapsed time | `number` of milliseconds |
| error | `CellError` (`text`, such as `"#N/A"`) |

A workbook's dates and times are wall-clock times with no zone. A `Date` is
an instant, so a date-time is placed in `timezone`: any zone
`Intl.DateTimeFormat` takes, an IANA name (`"Asia/Tokyo"`) or an offset
(`"+09:00"`). A date-time the zone cannot place, as one daylight saving
skips or has twice, stops the read with `datetime_unrepresentable`. A date
alone and a time of day are not `Date`s, which would put them at a midnight
or on a day the workbook never gave; `String()` of either is its ISO 8601
form (`2024-01-31`, `18:00:00.000`).

## Verifying a workbook

```js
import { Verifier } from 'xlsx-graft';

const verifier = new Verifier({ policy: { maxFormulaBytes: 32768, failOn: 'warn' } });
const result = verifier.verify('book.xlsx', {
  targets: ['excel >= 2016'],
  allowParts: ['macro'],
});
console.log(result.success ? 'ok' : 'not ok');
for (const d of result.diagnostics) console.error(`${d.severity} ${d.code}: ${d.message}`);
if (result.error) console.error(`${result.error.code}: ${result.error.message}`);
```

- `new Verifier({ policy })` takes the host's limits and rules as an object,
  its keys as the engine names them (camelCase; none is renamed, so the same
  policy file as the CLI's `--policy`, read with `JSON.parse`, works). The
  engine checks it there: a policy it does not take throws a
  `PolicyInvalidError`, whose `diagnostics` say what is wrong (for each key, a
  `policy_invalid` diagnostic). The options are `policy` and `addon`: another
  key throws a `TypeError` (`polcy` for `policy`), and so do options or a policy
  that is not a plain object (a `Map`). A `policy` of `null` is as if it were
  left out.
- `verify(path, rules)` and `verifyBytes(uint8Array, rules)` take the rules of
  the call as an object, each key optional: `targets`, `bestEffort`,
  `allowFunctions`, `allowParts` (arrays of strings) and `failOn` (`'warn'` to
  fail on a warning too). A key that is not one of these throws a `TypeError`
  (`target` for `targets`), and so do rules that are not a plain object (a
  `Map`), before the workbook is opened. `verify` takes a path or a `file:` URL.
  `verifyBytes` reads the array in place for the call, not copied.
- The result is successful when the engine's `ok` is true and its `error` is
  null: no error diagnostic, and with `failOn: 'warn'` (the call's or the
  policy's) no warning either, so such a result can fail with no error
  diagnostic.
  `result.value` is always `null`; `result.diagnostics` has what was found.
  `result.error` is set when the file cannot be read (`io`) or the call
  itself failed (`panic`, `null_arg`, `unknown_status`,
  `diagnostics_unreadable`). A fault of the rules is a `rules_invalid` or
  `target_invalid` diagnostic, and the workbook is not opened.
- The policy and the rules hold only the values JSON has, in plain objects and
  arrays. Any other value throws an error whose message says where it is
  (`"/policy/maxEntries"`): a `TypeError` for a function, a symbol, a BigInt, an
  instance of a class (a `Map`, a `Set`, a `Date`), a value of `JSON.rawJSON`, an
  `undefined` or a hole in an array and an object that contains itself, and a
  `RangeError` for NaN and an infinity. A key of an object whose value is
  `undefined` is as if it were left out. A `toJSON` method is not called. A
  key of an object that is a symbol throws a `TypeError` when it is enumerable;
  of an array, only the elements are read. A key that is not enumerable is never
  refused: a rule or an option is read by its name all the same, and such a key
  inside the policy or a value is not written. An object that inherits a key that
  is enumerable is not a plain object.
- A policy and rules that make more than 2 MiB of JSON throw a `RangeError`, and
  so do a policy or rules nested more than 100 objects and arrays deep, the
  policy or the rules themselves being the first.
- For a path with a lone surrogate, the package reads the file itself (Node.js
  opens the name with U+FFFD in place of the lone surrogate): if it cannot, the
  result is the `io` error and the engine does not check the rules.
- A lone surrogate in a string of the policy or the rules is written as
  U+FFFD, and the engine checks that string as it checks any other (a
  `policy_invalid`, `target_invalid` or `rules_invalid` diagnostic).
- A verifier does not change once it is made. A worker thread makes its own.

## Viewing a workbook

```js
import { Viewer } from 'xlsx-graft';

const viewer = new Viewer();
for (const part of viewer.tree('book.xlsx').value?.parts ?? []) {
  console.log(part.name, part.contentType);
}

const result = viewer.describeSheet('book.xlsx', { sheet: 'Data', range: 'A1:H50', maxRows: 20 });
const grid = result.value;
if (grid?.sheet) console.log(`${grid.sheet.name}: ${grid.shown}`);
for (const row of grid?.rows ?? []) {
  console.log(row.cells.map((cell) => [cell.ref, cell.value]));
}
if (result.error) console.error(`${result.error.code}: ${result.error.message}`);
```

- `tree(path)` lists the parts of a workbook and the relationships between
  them (the engine's `tree`); `describeSheet(path, request)` shows the cells
  of one sheet (`describe-sheet`). `treeBytes(uint8Array)` and
  `describeSheetBytes(uint8Array, request)` take the workbook's bytes, read in
  place for the call, not copied. The paths are as for `verify`.
- `request` is an object, each key optional: `sheet` (a name, or a number for
  an index from 0; the first sheet without it), `range` (an A1 range such as
  `'A1:H50'`), `maxRows` (1 to 10000, 100 without it) and `maxColumns` (1 to
  1000, 30 without it). A key that is not one of these throws a `TypeError`
  (`maxRow` for `maxRows`), and so does a request that is not a plain object (a
  `Map`), before the workbook is opened. A view takes no policy: the limits are
  the CLI's defaults.
- The value is a `Tree` or a `Grid`, frozen objects with one attribute for
  each key of the engine's JSON (see `Tree`, `TreePart`, `TreeRelationship`,
  `TreeTarget`, `Grid`, `GridTruncated`, `GridRow` and `GridCell`). Their lists
  are frozen arrays. A cell's `value` is the JSON's value: a `string`, a
  `number` (an elapsed time's milliseconds too; `2.0` and `2` are the same
  number), a `boolean`, and a `string` for a date, a time, a date-time and an
  error. Names and text are made for display (control characters removed, long
  text cut), so they are not exact; read the rows with `XlsxReader` for exact
  values.
- The result is successful when the engine's `ok` is true and its `error` is
  null. `result.value` is set also when it is not: a workbook with errors gives
  what could be read, a
  sheet that is not found (`error.code` `sheet_not_found`) gives a `Grid`
  whose `sheet` is `null`. `value` is `null` only when the call itself failed
  (`panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`, or `io`
  for a path with a lone surrogate whose file the package cannot read).
- A value the engine refuses (`range: 'nope'`, `maxRows: 0`, `sheet: 1.5`)
  throws a `RangeError` with the engine's message. Before the engine is called,
  a value that is NaN, an infinity or a string with a lone surrogate, and options
  of more than 2 MiB, throw a `RangeError`; a value that is not a string, a
  number or a boolean (a function, a symbol, a BigInt, an array, an object, also
  `new String('Data')`) throws a `TypeError`. A key whose value is `null` or
  `undefined` is as if it were left out.
- A viewer does not change once it is made. A worker thread makes its own.

## Writing a workbook

```js
import { CalendarDate, Cell, Writer } from 'xlsx-graft';

const writer = new Writer();
const result = writer.create(
  'out.xlsx',
  { default: { font: { name: 'Yu Gothic', size: 11 }, rowHeight: 20 }, modified: new Date() },
  (book) => {
    book.style('Head', { font: { bold: true } });
    book.style('Day', { numberFormat: 'yyyy/mm/dd' });
    book.addSheet('Report');
    book.rows(
      'Report',
      [
        ['Item', 'Day', 'Total'].map((name) => Cell.string(name, { style: 'Head' })),
        ['a', new CalendarDate(2026, 1, 15), 1],
        ['b', new CalendarDate(2026, 1, 16), 2],
      ],
      { columns: [{}, { style: 'Day' }] },
    );
    book.cell('Report', 'C4', Cell.formula('SUM(C2:C3)', { result: 3 }), { style: 'Head' });
    book.columnWidth('Report', 'B', 12);
    book.freezePanes('Report', { rows: 1 });
  },
);
console.log(result.success ? 'saved' : 'not saved');
for (const d of result.diagnostics) console.error(`${d.severity} ${d.code}: ${d.message}`);
if (result.error) console.error(`${result.error.code}: ${result.error.message}`);
```

`create` calls the function given last, the `build` function, with a session
(`book`). When `build` returns, the package saves the workbook. The examples
below go on from this one: they use its `writer`.

Editing a workbook that exists writes the changed workbook to another file:

```js
const edited = writer.open('out.xlsx', 'edited.xlsx', { modified: new Date() }, (book) => {
  book.style('Total', { numberFormat: '#,##0' });
  book.cell('Report', 'C2', 4200);
  book.styleCell('Report', 'C4', 'Total');
});
```

`cell` writes the value and keeps the format the cell had. A value of `null`
empties a cell of a sheet the opened workbook had, and keeps its format too.
`styleCell` writes the style alone and keeps the cell's value, in this example
the formula in C4. A style is laid over the format the cell had: what the style
does not give, such as a border, stays.

When `build` has to wait for something, give an `async` function to
`createAsync`. Its session also takes the rows as an async iterable, such as a
database cursor or an async generator. Here each line of `items.csv` is like
`a,1`:

```js
import { open } from 'node:fs/promises';

async function* items() {
  const file = await open('items.csv');
  try {
    for await (const line of file.readLines()) {
      const [item, count] = line.split(',');
      yield [item, Number(count)];
    }
  } finally {
    await file.close();
  }
}

const imported = await writer.createAsync('imported.xlsx', async (book) => {
  book.addSheet('Items');
  await book.rows('Items', items());
});
```

**`await` a row method that is given an async iterable.** Without the `await`,
the next op or the end of `build` usually comes while the rows are still being
read, which is a `TypeError` with nothing saved; do not count on a workbook, or
on an exception, from a call that is not awaited. `tsc` does not find the
mistake (the lint rule `no-floating-promises` does).

When the engine does not take a value, no file is written, and the result says
which call and which row it was:

```js
const days = ['2026-01-15', '2026/01/16'];
const refused = writer.create('refused.xlsx', (book) => {
  book.addSheet('Days');
  book.rows('Days', days.map((day) => [day]), { columns: [{ type: 'date' }] });
});
for (const d of refused.diagnostics) console.error(`${d.severity} ${d.code}: ${d.message}`);
const stop = refused.value?.stop;
if (stop) {
  console.error(`stopped at call ${stop.call}`);
  if (stop.item !== null) console.error(`the row of ${days[stop.item]}`);
}
```

It prints the diagnostic, `stopped at call 1` (calls are counted from 0, and
`addSheet` is call 0) and `the row of 2026/01/16`.

A table, a link and a note:

```js
const linked = writer.create('linked.xlsx', (book) => {
  book.addSheet('Sales');
  book.addTable('Sales', 'Sales', 'A1', ['Item', 'Amount']);
  book.rows('Sales', [
    ['tea', 3],
    ['coffee', 5],
  ]);
  book.hyperlink('Sales', 'A2', { url: 'https://example.com/tea', tooltip: 'About tea' });
  book.note('Sales', 'B2', 'Check the amounts', { author: 'Kim' });
});
```

### Starting and ending a session

- `new Writer({ policy, addon })` takes the host's policy, as `Verifier` does,
  and the path of the engine addon, both optional; a policy the engine does not
  take throws a `PolicyInvalidError`. Another key throws a `TypeError`, and so do
  options or a policy that is not a plain object. A writer has these methods, an
  argument in brackets being optional:

  ```text
  create(output, [options], build)          createAsync(output, [options], build)
  createBytes([options], build)             createBytesAsync([options], build)
  open(input, output, [options], build)     openAsync(input, output, [options], build)
  openBytes(data, [options], build)         openBytesAsync(data, [options], build)
  ```

  `input` and `output` are a path or a `file:` URL. The `Bytes` methods return
  the workbook in memory (`result.value.workbook`, a `Uint8Array`, `null` when
  the result failed). The `data` of `openBytes` is the workbook to edit, a
  `Uint8Array`, copied before `build` is called.
- The options are an object, each key optional:
  - `modified`, and for a new workbook `created`: the dates written to the
    workbook, each a `Date`, cut to the second. For a new workbook, when you
    give one of the two, the other is the same. Without them the engine writes
    no date, so the same ops make the same bytes, with one exception: a sheet
    protected with a password gets a random salt unless you give the `salt` too.
  - `timezone`: the zone whose wall-clock time a `Date` in a cell is written in,
    UTC by default. It does not change `created` and `modified`. `null` throws a
    `TypeError`; for the other options it is as if the key were left out.
  - `rules`: the rules of the call, an object as `verify` takes it
    (`{ rules: { targets: ['excel >= 2016'] } }`).
  - `default`, for a new workbook only: its `font` (`name` and `size`) and its
    `rowHeight`.
- When `build` ends normally, also with a `return` from the middle of it, the
  engine verifies the workbook and then writes it, replacing the file at
  `output` whole. When the result fails, the file at `output` stays as it was.
  The value `build` returns is not used. The session has no `save` or `close`.
- To give up a session, throw: a `return` saves. What is saved:

  | In `build` | Workbook | The call |
  | --- | --- | --- |
  | it returns, or its promise is fulfilled | saved, if it verifies | returns the result |
  | it throws, or its promise is rejected | not saved | throws, or rejects with, the same exception, not wrapped |
  | it catches an exception and ends normally | saved with the ops written before and after the exception | returns the result |
  | the same, when a row method given an async iterable was rejected with the exception | not saved | rejects with that exception |
  | it ends normally while such a row method is still reading | not saved | rejects with a `TypeError` |
  | the engine refused an op | not saved | returns a result that is not successful |

- A session used after `build` ended throws a `ClosedError`.
- A writer does not change once it is made. A worker thread makes its own.

### Synchronous and async methods

- Use `create`, `createBytes`, `open` and `openBytes` when `build` waits for
  nothing. When `build` has to wait for something, use the `Async` methods,
  which save when the promise of `build` is fulfilled.
- `Async` means that the method waits for `build`. It does not keep the event
  loop free: sending ops to the engine, and the verification and the save, block
  the JavaScript thread in these methods too. A server that must go on answering
  requests writes large workbooks in a worker thread.
- A `build` whose type says that it returns a promise does not compile in
  TypeScript when it is given to a synchronous method. At run time, one that
  returns a promise throws a `TypeError` with nothing saved.
- **Asynchronous work that `build` starts and does not wait for is not found**,
  by a type or at run time: `(book) => { void fill(book); }` given to `create`,
  and `async (book) => { fill(book); }`, without the `await`, given to
  `createAsync`. The workbook is saved without the ops that work writes later,
  and the result is a success. A later op throws a `ClosedError` inside that
  work, which is an unhandled rejection there and by default ends the Node.js
  process. The one exception is a row method of an `Async` session given an
  async iterable: when it is still reading, or was rejected, as `build` ends,
  nothing is saved (the table above).
- An `Async` method throws nothing. Every exception, one for a wrong argument
  too, rejects the promise it returns, and so does a `build` that returns no
  promise.
- An `Async` method has no time limit and cannot be cancelled: while the promise
  of `build` does not settle, neither does the method's, and the session stays
  open. Give a time limit to what `build` waits for (a query, a request). A
  `Promise.race` around the method does not close the session.
- The row methods `rows`, `appendRows` and `replaceRows` of an `Async` session
  take an async iterable and return a promise. An array or another synchronous
  iterable is written as by `create`, and they return nothing. Until the promise
  settles, no other op can be written: a method called meanwhile, also in a
  `Promise.all`, throws a `TypeError` (a row method given an async iterable
  rejects with it). Write one after the other.

### The methods of a session

- There is one method for each op except `create`, `open` and `save`, which the
  package sends itself. An argument in brackets, and each key in braces, is
  optional:

  ```text
  addSheet(name, [{ position }])               cell(sheet, at, value, [{ style, replaceFormat }])
  renameSheet(sheet, name)                     styleCell(sheet, at, style, [{ replaceFormat }])
  deleteSheet(sheet)                           merge(sheet, range, [{ clearValues }])
  moveSheet(sheet, position)                   unmerge(sheet, range)
  setSheetState(sheet, state)                  columnWidth(sheet, columns, width)
  activateSheet(sheet)                         rowHeight(sheet, row, height)
  setDefinedName(name, formula, [{ scope }])   freezePanes(sheet, [{ rows, columns }])
  removeDefinedName(name, [{ scope }])         protectSheet(sheet, [options])
  style(name, [format])                        unprotectSheet(sheet)
  rows(sheet, rows, [{ columns }])             rawOp(op)
  appendRows(sheet, rows, [{ columns }])       stopped
  replaceRows(sheet, rows, [{ columns }])
  autoFilter(sheet, range)
  addTable(sheet, name, at, columns, [{ lastRow, tableStyle, filterButtons }])
  hyperlink(sheet, range, { url, target, definedName, tooltip })
  note(sheet, at, text, [{ author }])
  ```

  `stopped` is a property. The reference pages
  [write-ops-workbook](../../engine/reference/pages/write-ops-workbook.md),
  [write-ops-content](../../engine/reference/pages/write-ops-content.md),
  [write-ops-tables](../../engine/reference/pages/write-ops-tables.md) and
  [write-ops-links](../../engine/reference/pages/write-ops-links.md) describe
  each op. `sheet` is the name of a sheet, the new one after `renameSheet`.
  `position` is counted from 1, and `state` is `'visible'`, `'hidden'` or
  `'veryHidden'`. `activateSheet` chooses the sheet Excel shows when it opens
  the workbook. `columns` of `columnWidth` is `'B'` or `'B:D'` and its `width`
  is in characters; a `height` is in points. `styleCell` is a `cell` op without
  a value. A `replaceFormat` of `true` gives the cell the format of the style
  alone, not laid over its own. An op that has no method is written with
  `rawOp`, an object with the engine's names as they are.
- Call `addTable` before the rows of the table on a sheet the session added. A
  `tableStyle` of `'none'` is no style, left out it is `TableStyleMedium2`, and
  without `lastRow` the table ends at the last row the sheet has when the
  workbook is saved, whatever its columns, and at least at the row below the
  header: give it when something else is below the table. A `lastRow` that is
  given is at least the row below the header row. An `autoFilter` of `null`
  removes the filter. `hyperlink` adds a link to a cell or a range, or replaces
  the link of the same range; it takes one of `url`, `target` (an object with
  the key `sheet` and, if wanted, `range`) and `definedName`, and writes no text
  and no format. A link that shares a cell with another and has not the same
  range is refused when the workbook is saved (`hyperlink_overlap`). `note`
  replaces the note of the cell.
- A key in braces above, or of the options of `style` and `protectSheet`, that
  is `null` or `undefined` is as if it were left out, and a key the method does
  not have throws a `TypeError`. A key inside a value (of `font`, of `target`,
  of a column, of a row or of a cell) is left out only when it is `undefined`:
  write `{ height: h ?? undefined, cells }`, as the engine refuses a `height` of
  `null`.
  For an argument that is not optional, `null` is sent as `null`
  (`columnWidth('Data', 'B', null)` removes the width of a column of a sheet the
  opened workbook had) and `undefined` throws a `TypeError`.
- The package renames no key. The keys inside a value, such as those of `font`,
  are the engine's, in camelCase: `vertical_align` does not compile in
  TypeScript, and in JavaScript the engine refuses it (`unknown_key`).
- `appendRows`, `replaceRows`, `unmerge`, `rowHeight`, `unprotectSheet`, a
  `clearValues` of `true` and a `replaceFormat` of `true` are for a sheet the
  opened workbook had; the engine refuses them on a sheet the session added.
  Give a row of an added sheet its height with the key `height` of a row object
  given to `rows`.
- The package does not check the content of a value; the engine does, and stops
  the session for one it does not take. The package reads each value once and
  writes what it read; a `toJSON` method is not called.
- `style(name, format)` declares a style, once and before a cell or a column
  uses its name. The name is for this session only: a session that opens the
  workbook later declares its styles again. The `format` has the keys `font`,
  `fill`, `border`, `alignment` and `protection`, each an object, and
  `numberFormat`, the format code. A color is `'#RRGGBB'` or `{ theme, tint }`,
  and a fill needs its `pattern` (for a fill of one color, `'solid'` with the
  color as `foreground`):

  ```text
  font:       name, size, bold, italic, strike, underline ('single', ...), color, verticalAlign
  fill:       pattern ('solid', ...), foreground, background
  border:     left, right, top, bottom, diagonal (each { style: 'thin', color }),
              diagonalUp, diagonalDown
  alignment:  horizontal ('center', ...), vertical, wrapText, shrinkToFit, indent, textRotation
  protection: locked, hidden (both matter only on a protected sheet)
  ```

  In TypeScript, a format kept in a variable needs `satisfies StyleFormat`, or
  the type of `'solid'` becomes `string`: `const HEAD = { fill: { pattern:
  'solid', foreground: '#DDEBF7' } } satisfies StyleFormat;`
- `protectSheet(sheet)` protects a sheet against changes, without a password.
  With one, the workbook is not encrypted: anyone can still read it. The keys of
  its options are `password`, `salt` (16 bytes in base64) and `spinCount`, which
  set how the password's hash is made (give them only with a `password`; the
  engine chooses one that is left out), and `allow`, what the protected sheet
  still allows, such as `{ allow: { formatColumns: true } }`. The keys of
  `allow`, each a boolean, are `selectLockedCells`, `selectUnlockedCells`,
  `formatCells`, `formatColumns`, `formatRows`, `insertColumns`, `insertRows`,
  `insertHyperlinks`, `deleteColumns`, `deleteRows`, `sort`, `autoFilter`,
  `pivotTables`, `editObjects` and `editScenarios`. The first two are `true`
  when left out, the others `false`.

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
- The rows are an array or another iterable, such as a generator. A row is an
  array of cells from column A, or an object with the keys `row` (its number,
  from 1), `height` (in points) and `cells`, the first two optional. One row
  alone is `[row]`. A row that `XlsxReader` read is written as `row.values`, or
  as `{ row: row.number, cells: row.values }` to keep the empty rows between the
  rows.
- A row without a number is written below the row before it, also when that row
  was written by an earlier call. The first row of `appendRows` goes below the
  last row the workbook stores for the sheet, which may be a row that has only a
  format or a height, and below the rows that earlier calls of the session
  wrote.
- On a sheet the opened workbook had, once `appendRows` has written a row, a
  `cell` must be above the first row it wrote (`row_in_appended_rows`): give a
  row of totals below the rows as the last row of `appendRows`. Do not use
  `replaceRows` on the same sheet as `cell`, `styleCell`, `appendRows`,
  `rowHeight` or a `merge` that clears values: the engine refuses them after
  `replaceRows` (`rows_replaced`), and `replaceRows` after them (`rows_edited`).
- `columns` is an array with an object for each column from A, with the optional
  keys `type` and `style`. It holds for every row of that call, a header too,
  and for no other call. The `style` is that of the column's cells that the rows
  write without a style of their own. The `type` says how a plain value is read:
  without one, a string is a string, a number a number and a boolean a boolean;
  with `'date'`, the string `'2026-01-15'` is a date. A `CalendarDate` and a
  cell made with `Cell.string` keep their own type in any column, so write the
  header of a `'date'` column with `Cell.string('Day')`: a plain string there is
  read as a date and refused. The types are in the reference page
  [rows-json](../../engine/reference/pages/rows-json.md).
- The package reads the rows one at a time and sends them as one or more ops, so
  the memory it uses does not grow with the number of rows. When it stops
  reading before the last row, because the engine stopped the session or a cell
  is refused, it closes the iterator (its `return()`), as `for...of` does: the
  `finally` of a generator runs.
- When a cell is refused with an exception in the middle of the rows, or the
  iterator throws, some rows before it may have been sent already. For
  synchronous rows, a `build` that catches the exception and goes on saves those
  rows, so let the exception leave `build` unless you want a workbook with part
  of the rows.

### Cells

| JavaScript | Cell |
| --- | --- |
| `null` | a row writes no cell; `cell` empties the cell of a sheet the opened workbook had (on a sheet the session added, the engine refuses it without a style: `required`) |
| `string`, `boolean`, `number` | the value, read by the column's type |
| `CalendarDate` | date |
| `TimeOfDay` | time of day |
| `Date` | date-time, the wall-clock time in the `timezone` of the options (UTC by default) |
| `CellError` | error (one that `XlsxReader` read; write a new one with `Cell.error('#N/A')`) |
| a plain object | a cell with a tag, as the functions of `Cell` make |

- **`undefined` is refused** with a `TypeError`, so that a misspelled property
  does not leave a column empty. For a value that may be missing, write
  `order.note ?? null`.
- **Give a date or a time a style with a number format**, such as `'yyyy/mm/dd
  hh:mm'`, or `'[h]:mm:ss'` for an elapsed time. In a row, give it to the
  column, as the first example does, or write the one cell as text with
  `Cell.date('2026-01-15', { style: 'Day' })`. With `cell`, give it in the
  options: `book.cell('Report', 'B5', day, { style: 'Day' })`. A workbook stores
  a date as a number: without such a format Excel shows the number, and
  `XlsxReader` reads it as a `number`.
- A `Date` is an instant, written as the wall-clock time in `timezone`:
  `new Date('2026-01-15T15:00:00Z')` is 15:00 on January 15 by default and
  00:00 on January 16 with `{ timezone: 'Asia/Tokyo' }`. To write what
  `XlsxReader` read with a `timezone`, give the same one here. For a day alone,
  write a `CalendarDate` (its month is from 1), and for a time alone
  `new TimeOfDay(18, 30, 0, 0)` (hour, minute, second, millisecond). Both throw a
  `RangeError` for a date or a time that does not exist, such as February 30, and
  a `TypeError` for a part that is not a number. The year of a date is from 1 to
  9999, also for a `Date`.
- An instance of a class derived from `Date` is written as the instant it holds:
  its own methods are not called. The same goes for `created` and `modified`.
- A JavaScript number does not hold every integer past 2^53 (`2 ** 53`). The
  engine refuses such an integer (`inexact_integer`) between -2^63 and 2^64, and
  writes one outside that range, or at an end of it, rounded, with no
  diagnostic. Give a long identifier as a string from the start, as
  `Cell.string('9007199254740993')`: a `number` has already lost its digits. For
  a `BigInt`, write `Cell.string(String(id))`, or `Number(id)` when it is small
  enough. NaN and the infinities throw a `RangeError`.
- The functions of `Cell` make a cell that says its type, each with `{ style:
  'Head' }` as an optional last argument: `Cell.string`, `number`, `bool`,
  `date`, `time`, `datetime`, `duration` and `error`. `Cell.value` makes one
  that is read by the column's type. `Cell.date`, `time`, `datetime` and `error`
  take text (`'2026-01-15'`, `'18:30:00'`, `'2026-01-15T18:30:00'`, `'#N/A'`),
  not a `Date` or a `CalendarDate`. A style is given in the cell or in the
  options of `cell`, not in both.
- An elapsed time is `Cell.duration('36:15:00')` or `Cell.duration({
  milliseconds: 130500000 })`. A number alone is refused, as it does not say its
  unit. `XlsxReader` reads an elapsed time as a number of milliseconds, so
  writing `row.values` back makes it a plain number: write that column with
  `Cell.duration({ milliseconds: value })`. The value read does not say that it
  was an elapsed time, so you must know which column holds one.
- `Cell.formula('SUM(C2:C3)', { result, array, style })` is a formula, written
  without the `=`. The `result` is the value it was last calculated to. Excel
  calculates the workbook when it opens it. Until Excel has saved it,
  `XlsxReader` reads the value a formula last had, also when the cells it uses
  were changed since, and `null` for a formula written without a `result`. When
  `targets` or `bestEffort` of the rules names an application other than Excel,
  the engine writes no `result`, and it removes the values the formulas of an
  opened workbook had when the session writes a formula, or a value to a sheet
  that workbook had: `XlsxReader` reads `null`.
- Any other value, such as an array or a `Map`, throws a `TypeError` whose
  message says where it is. A plain object holds only the values JSON has: a
  `Date` inside one throws a `TypeError`, and so does an enumerable key that is a
  symbol.

### When a session stops, and the result

- The engine ends a session at its first op that is not valid or is refused.
  The reason is in `result.diagnostics`, and no file is written. The methods
  then send nothing, so a `build` that never reads `book.stopped` runs to its
  end, and the result is the same. A long `build` can read `book.stopped` and
  return early; reading it first sends the ops written so far.
- `result.value.stop` says where: `call` is the number, from 0, of the method
  call on the session that the engine stopped at (every method counts, `style`,
  `rawOp` and a call that threw too, but not `stopped`), and `item` is the
  number, from 0, of the row among those given to that call of `rows`,
  `appendRows` or `replaceRows`. The diagnostic says what was refused. `stop` is
  set only when the engine ended the session at an op that a call wrote, on
  reading that op. A result can fail with a `stop` of `null` (a fault in the
  options, or one found while the workbook is saved, for example): the
  diagnostics, or `result.error`, then say why. `item` is `null` for a call of
  any other method, and when the diagnostic points at none of the rows given to
  the call (a fault in `columns`, for example). As 0 is a row too, compare
  `item` with `null`.
- The result is successful when the engine's `ok` is true and its `error` is
  null. A session that
  stopped, or whose workbook did not verify, fails with `diagnostics` and no
  `error`, so look at `result.success`, not at `result.error` alone.
  `result.error` is set when the host or the engine failed (`io`, `panic`,
  `null_arg`, `unknown_status`, `diagnostics_unreadable`). An input that cannot
  be read is an `io` error, and `build` is called all the same, unlike the
  callback of `XlsxReader.open`: the session reads the input itself.
- `result.value` is a `WriteOutput` (`workbook`, `sheets`, `stylesPart`,
  `carriedDiagnostics`, `stop`), also when the result failed. It is `null` only
  when the session could not be started (`build` is then not called) or the
  package got no result it could read.
- A stack overflow (a `RangeError`) thrown by a method of the session can leave
  none, some or all of its op written. Do not catch it and go on: let it leave
  `build`, and run the whole write again from the start. If `build` does catch
  it and go on, and the package cannot tell which ops the engine took, nothing
  is saved: `stopped` is true, and the other methods, and the writer's call when
  `build` ends, throw a `ClosedError` whose `cause` is that exception.

## The engine's version

```js
import { version } from 'xlsx-graft';

const result = version();
if (result.success) {
  console.log(result.value);
} else {
  for (const d of result.diagnostics) {
    console.error(`${d.code}: ${d.message}`);
  }
}
```

Calls return a `Result` rather than throwing. What throws is a missing
engine addon (`LibraryNotFoundError`), a book or a write session used after its
callback (`ClosedError`), a policy the engine does not take, given to a
`Verifier` or a `Writer` (`PolicyInvalidError`), a call this package built
wrongly, which the engine refuses (`XlsxGraftError`: a bug of the package), and
a call made wrongly (a `TypeError` or a `RangeError`):

- in `version`, `new Verifier`, `new Viewer` and `new Writer`: options that are
  not a plain object, a key that is not an option, a policy that is not a plain
  object
- in `new Diagnostic`: a key that a diagnostic does not have, a `code`,
  `severity` or `message` that is not a string, a `detail` that is neither a
  string nor `null`, an `args`, `location`, `decidedBy` or `fix` that is not a
  plain object (the last two may be `null`) or that holds a value JSON does not
  have, NaN, an infinity, an object with an enumerable key that is a symbol or
  an object that contains itself
- in `new CalendarDate`, `new TimeOfDay` and `new CellError`: a part that is not a
  number, a number that no date or time has there, a `text` that is not a string
- in reading: no callback, one that returns a promise, options that are not a
  plain object, a key that is not an option, a zone `Intl` does not take, `data`
  that is not a `Uint8Array`, a sheet that is neither a name nor an index
- in verifying: a policy and rules of more than 2 MiB of JSON, rules that are
  not a plain object, a key that is not a rule, `data` that is not a
  `Uint8Array`
- in viewing: a sheet request that is not a plain object, a key a request does
  not have, a value of one the engine refuses, a value that is not a string, a
  number or a boolean, NaN, an infinity, a string with a lone surrogate, options
  of more than 2 MiB, `data` that is not a `Uint8Array`
- in writing: a `build` that is not a function, or that returns a promise to a
  synchronous method or none to an `Async` one, options or rules that are not a
  plain object, a key the options or the rules do not have, `data` that is not a
  `Uint8Array`, rows that are not an iterable, a row that is neither an array nor
  a row object, an `undefined` where a value is needed, a cell of a type that is
  not in the table of § Cells, a style given twice, an op while the rows of an
  async iterable are read, a date of the options that is not a `Date`, a `Date`
  that is invalid or whose year is not from 1 to 9999, a zone `Intl` does not
  take, NaN, an infinity, a lone surrogate in a path, in `default` or in a string
  given to a method of the session
- in `version`, the three constructors and `XlsxReader`: an `addon` that is not a
  string, also when `XLSX_GRAFT_ADDON` is set (`null` and an empty string are as
  if it were left out)
- in reading and in writing: a `timezone` that is not a string
- in the policy (`new Verifier`, `new Writer`), in verifying and in writing: a
  value JSON does not have, such as a function, a `Map` or NaN, an object with an
  enumerable key that is a symbol, and a policy or rules nested more than 100
  objects and arrays deep
- in all of them: a path that is neither a string nor a `file:` URL, and a URL that
  Node.js makes no path of, such as one that is not a `file:` URL, one with `%2F` or
  one with a `%` that is not the escape of UTF-8 text; which others there are depends
  on the operating system. Make the URL of a file with `pathToFileURL` of
  `node:url`, which escapes its name (one with a lone surrogate has no URL)

`new Writer` throws its own, for options, a policy or an addon it cannot use, and
a method of a write session throws inside `build`. A `Writer`'s method throws
the rest; an `Async` one rejects its promise instead.

The package is ESM; `require('xlsx-graft')` loads it as well, through
Node.js's `require()` of ES modules.

## Where the engine addon comes from

The package never downloads anything. It loads the first of:

1. the path in `XLSX_GRAFT_ADDON` (an empty value counts as unset)
2. the `addon` option of `version`, `Verifier`, `Writer`, `Viewer` and
   `XlsxReader`: `{ addon: '/path/to/xlsx_graft.node' }`
3. the addon of this platform's package, `@xlsx-graft/<os>-<cpu>[-gnu|-msvc]`,
   which npm installs with this package (as an optional dependency) on Linux
   (glibc) x64 and arm64, macOS x64 and arm64, and Windows x64

It loads only the first one set: when `XLSX_GRAFT_ADDON` is set, the `addon`
option is not used, also when the addon the variable names cannot be loaded or
lacks a function this package calls. The message of the `LibraryNotFoundError`
then says which of the three named the addon, and how to set that right.

On Linux the engine needs glibc 2.36 or newer. An older one is not checked at
install time, and the engine may fail to load.

Node.js 24 or newer. No dependencies.

## Development

Everything runs in Docker through `make` at the repository root; you need no
Node.js installed. See [docs/sdk.md](../../docs/sdk.md).

```sh
make sdk:verify:js
```
