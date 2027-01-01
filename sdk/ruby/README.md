# xlsx_graft (Ruby)

Ruby bindings for [xlsx-graft](https://github.com/kengos/xlsx-graft), an
engine that reads, verifies, creates and edits xlsx workbooks. The engine is
a shared C library (`libxlsx_graft_capi`) loaded through fiddle.

## Reading a sheet's rows

```ruby
require "xlsx_graft"

result = XlsxGraft::XlsxReader.open("book.xlsx", timezone: "+09:00") do |book|
  book.sheets.each { |sheet| puts "#{sheet.index} #{sheet.name} (#{sheet.kind}, #{sheet.state})" }
  book.sheet("Data").each_row do |row|
    puts "#{row.number}: #{row.values.inspect}"
  end
end
warn "#{result.error.code}: #{result.error.message}" if result.error
result.diagnostics.each { |d| warn "#{d.severity} #{d.code}: #{d.message}" }
```

- `XlsxReader.open_bytes(string)` reads a workbook from its bytes.
- `book.sheet` takes a name (letter case aside) or an index (from 0, hidden
  sheets and chartsheets counted); the first sheet when given neither. To
  look for a sheet, look in `book.sheets`: a sheet asked for and refused
  fails the result.
- `each_row` reads one row at a time. Only the rows the sheet writes come,
  each with its number from 1 and its values from column A, `nil` where a
  column has none. Without a block it returns an Enumerator.
- The book and its rows are closed when the block ends, however it ends.
  Using them after raises `XlsxGraft::ClosedError`. An exception your
  block raises is yours: it comes out of `open`, the book closed first.
- `result.value` is the block's value on success only; let the block end
  rather than `break` out of it, which returns the break's value instead
  of the result. To keep the rows
  read before a problem stopped the reading, collect them in a variable
  outside the block.
- The result is successful when nothing stopped the call and no diagnostic
  is an error, as `xlsx-graft read`'s `ok`. Nothing leaves your block
  early: a sheet refused reads no rows (an unreadable workbook lists no
  sheets), and `result.error.code` says why (`sheet_not_found`,
  `sheet_ambiguous`, `sheet_not_worksheet`, `sheet_unreadable`,
  `workbook_unreadable`, `io`, ...). A problem inside the sheet stops its
  rows; its diagnostic says what and where.

| Cell | Ruby |
| --- | --- |
| empty | `nil` |
| string | `String` |
| number | `Float` |
| boolean | `true` / `false` |
| date | `Date` |
| time of day | `XlsxGraft::TimeOfDay` (hour, minute, second, millisecond) |
| date-time | `Time` in `timezone:` (UTC by default) |
| elapsed time | `Float` of seconds |
| error | `XlsxGraft::CellError` (`text`, such as `"#N/A"`) |

A workbook's dates and times are wall-clock times with no zone; `timezone:`
takes what `Time.new(in:)` takes (`"UTC"`, `"+09:00"`, a timezone object).
An IANA name such as `"Asia/Tokyo"` is not one of them: pass a timezone
object (`TZInfo::Timezone.get("Asia/Tokyo")`) instead. A date-time the
object's rules cannot place, as one daylight saving skips, stops the read
with `datetime_unrepresentable`.

## Messages and their `detail`

The `message` of `result.error` is one short line. When it quotes a path, a sheet
name you gave, a timezone object or the operating system's words and cuts the
text or takes a character from it, `detail` is the same message with the text
whole, line feeds and control characters included; otherwise `detail` is nil.
So `detail || message` is the fullest there is:

```ruby
if result.error
  # inspect escapes what a terminal would act on.
  warn "#{result.error.code}: #{(result.error.detail || result.error.message).inspect}"
end
```

Log `message`: it is one line. `detail` keeps line breaks and control
characters, so escape it before you write it to a log or a terminal.

`detail` is as long as what you passed, and always valid UTF-8. What a message
quotes from the workbook stays cut, with no `detail`; the diagnostics of
`result.diagnostics` have none (`args["detail"]` of some codes is another
thing, the workbook's words). Nor has a result the gem could not read
(`diagnostics_unreadable`).

## Verifying a workbook

```ruby
require "xlsx_graft"

verifier = XlsxGraft::Verifier.new(policy: { max_formula_bytes: 32_768, fail_on: "warn" })
result = verifier.verify("book.xlsx", targets: ["excel >= 2016"], allow_parts: ["macro"])
puts(result.success? ? "ok" : "not ok")
result.diagnostics.each { |d| warn "#{d.severity} #{d.code}: #{d.message}" }
warn "#{result.error.code}: #{result.error.message}" if result.error
```

- `Verifier.new(policy:)` takes the host's limits and rules as a Hash, keys in
  snake_case or camelCase (the same policy file as the CLI's `--policy`, read
  with `JSON.parse`, works). The engine checks it there: a policy it does not
  take raises `XlsxGraft::PolicyInvalid`, whose `diagnostics` say what is wrong
  (for each key, a `policy_invalid` diagnostic).
- `verify(path, ...)` and `verify_bytes(data, ...)` take the rules of the
  call as keywords, each optional: `targets:`, `best_effort:`,
  `allow_functions:`, `allow_parts:` (Arrays of Strings) and `fail_on:`
  (`"warn"` to fail on a warning too).
- The result is successful when the engine's `ok` is true: no error
  diagnostic, and with `fail_on: "warn"` (the call's or the policy's) no
  warning either, so such a result can fail with no error diagnostic.
  `result.value` is always `nil`; `result.diagnostics` has what was found.
  `result.error` is set when the file cannot be read (`io`) or the call
  itself failed (`panic`, `null_arg`, `unknown_status`,
  `diagnostics_unreadable`). A fault of
  the rules is a `rules_invalid` or `target_invalid` diagnostic, and the
  workbook is not opened.
- A policy and rules that make more than 2 MiB of JSON, or a value JSON cannot
  write, or a policy that is not a Hash, raise `ArgumentError`; a path or data of the wrong class raises
  Ruby's own `TypeError` or `NoMethodError`. For a path that is not UTF-8, the
  gem reads the file itself: if it cannot, the result is the `io` error and
  the rules are not checked.
- A verifier does not change once it is made: share one between threads, and
  call it from them at once.

## Viewing a workbook

```ruby
require "xlsx_graft"

viewer = XlsxGraft::Viewer.new
tree = viewer.tree("book.xlsx").value
tree.parts.each { |part| puts "#{part.name} #{part.content_type}" }

result = viewer.describe_sheet("book.xlsx", sheet: "Data", range: "A1:H50", max_rows: 20)
grid = result.value
puts "#{grid.sheet.name}: #{grid.shown}" if grid&.sheet
grid&.rows&.each { |row| p row.cells.map { |cell| [cell.ref, cell.value] } }
warn "#{result.error.code}: #{result.error.message}" if result.error
```

- `tree(path)` lists the parts of a workbook and the relationships between
  them (the engine's `tree`); `describe_sheet(path, ...)` shows the cells of
  one sheet (`describe-sheet`). `tree_bytes(data)` and
  `describe_sheet_bytes(data, ...)` take the workbook's bytes.
- `describe_sheet` takes `sheet:` (a name, or an Integer index; the first
  sheet without it), `range:` (an A1 range such as `"A1:H50"`), `max_rows:`
  (1 to 10000, 100 without it) and `max_columns:` (1 to 1000, 30 without it),
  each optional. A view takes no policy: the limits are the CLI's defaults.
- The value is a `XlsxGraft::Tree` or `XlsxGraft::Grid`, plain `Data` objects
  with one attribute for each key of the engine's JSON (`relationships_known`
  for `relationshipsKnown`; see `Tree`, `TreePart`, `TreeRelationship`,
  `TreeTarget`, `Grid`, `GridTruncated`, `GridRow` and `GridCell`). A cell's
  `value` is the JSON's value: a String, a Float, an Integer of milliseconds
  for an elapsed time, a boolean, and a String for a date, a time or a
  date-time. Names and text are made for display (control characters removed,
  long text cut), so they are not exact; read the rows with `XlsxReader` for
  exact values.
- The result is successful when the engine's `ok` is true, and its `value` is
  set also when it is not: a workbook with errors gives what could be read, a
  sheet that is not found (`error.code` `sheet_not_found`) gives a `Grid` whose
  `sheet` is `nil`. `value` is `nil` only when the call itself failed
  (`panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`, or `io`
  for a path that is not UTF-8 whose file the gem cannot read).
- A value the engine refuses (`range: "nope"`, `max_rows: 0`, `sheet: 1.5`)
  raises `ArgumentError` with the engine's message. So do an Integer beyond
  what a double holds, a value JSON cannot write, and options of more than
  2 MiB, before the engine is called.
- A viewer does not change once it is made: share one between threads, and
  call it from them at once.

## Writing a workbook

```ruby
require "xlsx_graft"

writer = XlsxGraft::Writer.new
result = writer.create("out.xlsx", modified: Time.now) do |book|
  book.style("Head", font: { bold: true })
  book.add_sheet("Report")
  book.rows("Report", [[XlsxGraft::Cell.string("Item", style: "Head"),
                         XlsxGraft::Cell.string("Total", style: "Head")],
                       ["a", 1],
                       ["b", 2]],
            columns: [{ type: "string" }, { type: "number" }])
  book.cell("Report", "B4", XlsxGraft::Cell.formula("SUM(B2:B3)", result: 3), style: "Head")
  book.freeze_panes("Report", rows: 1)
end
puts(result.success? ? "saved" : "not saved")
result.diagnostics.each { |d| warn "#{d.severity} #{d.code}: #{d.message}" }
warn "#{result.error.code}: #{result.error.message}" if result.error
```

Editing a workbook that exists writes the changed workbook to another file:

```ruby
edited = writer.open("out.xlsx", "edited.xlsx", modified: Time.now) do |book|
  book.style("Total", number_format: "#,##0")
  book.cell("Report", "B2", 4200)
  book.cell("Report", "B4", style: "Total")
end
```

`cell` with a value writes the value; with `style:` alone it writes the style
and keeps the cell's value, in this example the formula in B4.

A table, a link and a note:

```ruby
reported = writer.create("report.xlsx", modified: Time.now) do |book|
  book.add_sheet("Report")
  book.add_table("Report", "Sales", "A1", %w[Item Amount])
  book.rows("Report", [["a", 1], ["b", 2]])
  book.hyperlink("Report", "A2", url: "https://example.com/guide")
  book.note("Report", "B2", "Check this", author: "Kim")
end
```

On a sheet the session added, call `add_table` before the rows of the table.

- `Writer.new(policy:, library:)` takes the host's policy, as `Verifier.new`
  does; a policy the engine does not take raises `XlsxGraft::PolicyInvalid`.
  There are four entry points, each taking a block:
  `create(output, ...)`, `create_bytes(...)`, `open(input, output, ...)` and
  `open_bytes(data, ...)`. The `_bytes` forms return the workbook in memory
  (`result.value.workbook`, BINARY); `open_bytes` also takes its input as
  bytes. Each takes the rules of the call as keywords, each optional:
  `targets:`, `best_effort:`, `allow_functions:`, `allow_parts:` and
  `fail_on:`; the dates `save` writes as `created:` and `modified:` (a
  Time is written in UTC to the second, a String as it is; `open` and
  `open_bytes` take `modified:` only); and, for `create` and
  `create_bytes`, `default:` (the `default` of the `create` op, such as
  `{ font: { name: "Yu Gothic", size: 11 }, row_height: 20 }`). Without
  `created:` and `modified:`, the engine writes no date, so the same ops
  make the same bytes (a sheet protected with a password aside, unless you
  give the `salt:` too).
- The block is the session. When it returns, the gem sends `save` and the
  engine verifies the workbook and then writes it, replacing the file at
  `output` whole. When the result fails, the file at `output` stays as it was.
  The block's own value is not used. When the block raises, or leaves with
  `break`, `return` or `throw`, nothing is saved and the file is not written;
  the exception is raised again, or the `break` value is returned, as without
  a session. The book has no `save` or `close`, and a book used after its
  block ended raises `XlsxGraft::ClosedError`.
- There is one method on the book for each op except `create`, `open` and
  `save`: `add_sheet`, `rename_sheet`, `delete_sheet`, `move_sheet`,
  `set_sheet_state`, `activate_sheet`, `set_defined_name`,
  `remove_defined_name`, `style`, `rows`, `append_rows`, `replace_rows`,
  `cell`, `merge`, `unmerge`, `column_width`, `row_height`, `freeze_panes`,
  `protect_sheet`, `unprotect_sheet`, `add_table`, `auto_filter`, `hyperlink`
  and `note`. A value the op needs is a positional argument, in the order of
  the op's table in the reference pages `write-ops-workbook`,
  `write-ops-content`, `write-ops-tables` and `write-ops-links`
  (`xlsx-graft reference <page>`); a key it may leave out is a keyword. A
  keyword left out or nil is not sent, and a positional nil is sent as `null`
  (`column_width("Data", "B", nil)` removes the width, and
  `auto_filter("Data", nil)` the filter). The keys of a Hash such as `font:`,
  `allow:` or `target:` may be snake_case or camelCase. A method returns nil.
  The gem does not check the content of a value (only an
  `XlsxGraft::TimeOfDay` checks its parts, when it is made); the engine does,
  and stops the session for one it does not take. An op that has no method is
  written with `raw_op(hash)`, with the engine's names as they are.
- `add_table` writes the header row of a table: without `last_row:` the table
  ends at the last row the sheet has when the workbook is saved, whatever its
  columns, and at least at the row below the header (give it when something
  else is below the table; a given one is at least the row below the header
  row), `table_style: "none"` is no style and left out is `TableStyleMedium2`.
  `auto_filter` with nil removes the filter. `hyperlink` takes one of `url:`,
  `target:` and `defined_name:`, and writes no text and no format; it adds a
  link to a cell or a range, or replaces the link of the same range, and a
  link that shares a cell with another and has not the same range is refused
  when the workbook is saved (`hyperlink_overlap`). `note` replaces the note
  of the cell.
- `rows`, `append_rows` and `replace_rows` take rows: anything with `each`,
  read one at a time, each row an Array of cells, or a Hash
  `{ row: 2, height: 30, cells: [...] }`. `columns:` is an Array of
  `{ type:, style: }` Hashes. The gem sends the rows as the lines of several
  ops of the same name on the same sheet, each line at most a size the gem
  chooses, or at most the policy's `maxOpsLineBytes` when the policy's value
  is smaller, so the memory used does not grow with the number of rows; a
  row that leaves out `row` is numbered after the row before it, across
  lines too. A row that alone makes a line longer than this limit is sent
  alone, and the engine decides whether it is too large. An object without
  `each` (nil, a number) is sent as the value of `rows`, and the engine
  refuses it (`wrong_type`). A row method first sends the ops the gem holds,
  and reads no rows when the session has stopped. It sends each op line once
  the line is complete, and when the engine stops the session at that line it
  reads no more rows (the row that closed the line has been read and is not
  sent). When a cell raises `ArgumentError` in the middle of the rows (or the
  caller's own `each` raises), the op lines completed before that row have
  been sent; a block that rescues the exception and goes on saves those rows,
  and the rows read after the last completed line are not sent; when the
  exception leaves the block, nothing is saved. `rows` writes to a sheet
  the session added: a row must come after the last row written, and a `cell`
  after the last cell written, from the top down and left to right (otherwise
  `row_out_of_order` or `cell_behind_rows`); `append_rows` and `replace_rows`
  write to a sheet the opened workbook had. A style is declared with `style`
  before a cell or column uses it.
- A cell is nil (a row writes no cell; `cell` empties the cell of a sheet the
  opened workbook had, and on a sheet the session added the engine refuses it
  without a `style:`: `required`), a String, an Integer, a Float, true or
  false (read by the column's type), a Date, a Time (written as its
  own wall-clock time, not converted to UTC), an `XlsxGraft::TimeOfDay`
  (`hour:` an Integer from 0 to 23, `minute:` and `second:` from 0 to 59,
  `millisecond:` from 0 to 999), an `XlsxGraft::CellError`, or a Hash with a tag
  (`{ formula: "SUM(B2:B3)", result: 3 }`). The functions of `XlsxGraft::Cell`
  build the Hash: `Cell.string`, `number`, `bool`, `date`, `time`,
  `datetime`, `duration`, `error`, `value` and `formula`. `cell(sheet, at,
  value, style:)` may leave the value out to write the style alone, keeping the
  cell's value.
- The engine ends a session at its first op that is not valid or is
  refused. `book.stopped?` tells (it first sends the ops written so far);
  once it is true, the methods send nothing. The reason is in
  `result.diagnostics`, with the `line` of the op, and no file is written. A
  block that never asks goes on to its end and the same result comes.
  `result.value.stop` is an `XlsxGraft::WriteOutputStop(call, item)`: the
  number (from 0) of the call of the block the engine stopped at, `raw_op`
  included, and, when the engine stopped at a row of the rows given to
  `rows`, `append_rows` or `replace_rows`, the `item`, the number (from 0)
  of the row among those rows. The `stop` is nil when the session did not
  stop at a call of the block; `item` is nil when the stop is not at a row.
- The result is successful when the engine's `ok` is true; a session that
  stopped, or whose workbook did not verify, fails with `diagnostics` and no
  `error`. `result.error` is set when the host or the engine failed (`io`,
  `panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`).
  `result.value` is an `XlsxGraft::WriteOutput` (`workbook`, `sheets`,
  `styles_part`, `carried_diagnostics`, `stop`), also when the result
  failed; it is nil only when the gem got no result JSON it could read.
- A block missing, a path that is not UTF-8, a value JSON cannot write, a
  cell of a class the gem does not convert (a Symbol, a BigDecimal or a
  DateTime, for example), a cell Hash that has `style` while `style:` is
  given too, and a cell Hash with a key the `cell` op sets itself (`op`,
  `sheet`, `at`) raise `ArgumentError`. So do `XlsxGraft::TimeOfDay.new` and
  `with` for a part that is not an Integer in its range (`7.0`, `"7"`, `24`).
- A writer does not change once it is made: share one between threads, each
  making sessions of its own.
- An exception can interrupt the book while it holds or sends an op
  (`Timeout`'s, or Ctrl-C's), and the gem cannot tell then whether the engine
  took the op. A block that does not rescue it ends as with any exception. When
  the block rescues it and goes on, nothing is saved: `book.stopped?` is true,
  an op raises `XlsxGraft::SessionInterrupted`, and so does the writer's call
  when the block ends. Run the whole write again.
- Do not rescue such an exception around an op and go on, even when
  `book.stopped?` is false: the exception can also come before or after the gem
  sends the op, or between two lines of rows, so none, some or all of the op may
  be written. Let the exception leave the block, and run the whole write again.
  To save what is written so far on Ctrl-C, set a flag in a `trap` handler and
  leave the loop between two ops when it is set.
- An exception that comes while the engine saves the workbook, after the block,
  can leave the workbook written: look at the output before you run the write
  again on a workbook it edits in place.
- Do not write in a signal `trap` handler: the book takes a Mutex, which Ruby
  refuses there, so its methods raise `ThreadError`, and a session made in the
  handler is not closed. Write from a thread the handler starts and does not
  join, or set a flag the block reads. A `ThreadError` the handler does not
  rescue can interrupt the book as any exception does.

## The engine's version

```ruby
require "xlsx_graft"

result = XlsxGraft.version
if result.success?
  puts result.value
else
  result.diagnostics.each { |d| warn "#{d.code}: #{d.message}" }
end
```

Calls return a `XlsxGraft::Result` rather than raising. What raises is a
missing engine library (`XlsxGraft::LibraryNotFound`), a book used after
its block (`XlsxGraft::ClosedError`), a policy the engine does not take
(`XlsxGraft::PolicyInvalid`), a write session an exception interrupted
(`XlsxGraft::SessionInterrupted`), and a call made wrongly
(`ArgumentError`: no block, rules too large or not JSON, a zone `Time` does not take, a sheet that is
neither a name nor an index).

## Where the engine library comes from

The gem never downloads anything. It loads the first of:

1. the path in `XLSX_GRAFT_LIBRARY` (an empty value counts as unset)
2. the `library:` argument, as in `XlsxGraft.version(library: "/path/to/libxlsx_graft_capi.so")`
   or `XlsxReader.open(path, library: ...)`
3. the copy shipped inside the gem, in `lib/xlsx_graft/native/`

The gem for a platform ships the library, so `gem install xlsx_graft` needs no
engine of its own on Linux (glibc), macOS and Windows x64. On any other
platform RubyGems installs the gem with no engine, and loading it raises an
error that names the three ways above.

On Linux the engine needs glibc 2.36 or newer. An older one is not checked at
install time, and the engine may fail to load.

Ruby 3.4 or newer.

## Development

Everything runs in Docker through `make` at the repository root; you need no
Ruby installed. See [docs/sdk.md](../../docs/sdk.md).

```sh
make sdk:verify:ruby
```
