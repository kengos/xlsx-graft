# xlsx-graft (Go)

Go bindings for [xlsx-graft](https://github.com/kengos/xlsx-graft), an engine
that reads, verifies, creates and edits xlsx workbooks. The engine is its CLI,
`xlsx-graft`, which the package runs as a subprocess.

Go 1.26 or newer. No dependencies.

## Reading a sheet's rows

```go
import xlsxgraft "github.com/kengos/xlsx-graft/sdk/go"

tokyo, _ := time.LoadLocation("Asia/Tokyo")
result, err := xlsxgraft.Open(ctx, "book.xlsx", func(book *xlsxgraft.Book) (int, error) {
	sheets, err := book.Sheets()
	if err != nil {
		return 0, err
	}
	for _, s := range sheets {
		fmt.Printf("%d %s (%s, %s)\n", s.Index, s.Name, s.Kind, s.State)
	}
	rows := book.Sheet("Data").Rows()
	defer rows.Close()
	count := 0
	for rows.Next() {
		row := rows.Row()
		fmt.Println(row.Number, row.Values)
		count++
	}
	return count, rows.Err()
}, xlsxgraft.WithLocation(tokyo))
if err != nil {
	log.Fatal(err)
}
if result.Error != nil {
	fmt.Fprintf(os.Stderr, "%s: %q\n", result.Error.Code, cmp.Or(result.Error.Detail, result.Error.Message))
}
for _, d := range result.Diagnostics {
	fmt.Fprintf(os.Stderr, "%s %s: %s\n", d.Severity, d.Code, d.Message)
}
```

- `WithLocation` (UTC by default) and `WithCLI` (the CLI's path) may be
  left out.
- `xlsxgraft.OpenBytes(ctx, data, ...)` reads a workbook from its bytes,
  written to a temporary file of the book's own, which only your user may
  read, removed when it closes. When it cannot be written, the result fails
  with `io` and the function is not called; so does a path given to
  `Open` that is empty or holds a NUL, with `invalid_arg`.
- `book.Sheet(name)` takes a name (letter case aside), `book.SheetAt(index)`
  an index (from 0, hidden sheets and chartsheets counted); `SheetAt(0)` is
  the first sheet. To look for a sheet, look in `book.Sheets()`: a sheet
  asked for and refused fails the result.
- `Rows` is pulled as a `bufio.Scanner` is (`Next`, `Row`, `Err`), one row at
  a time, as the CLI prints it. Only the rows the sheet writes come, each
  with its number from 1 and its values from column A, `nil` where a column
  has none. Stopping early (`Close`) stops the CLI at the next output it
  flushes, waited for, and is no failure; a run stopped early reports no
  diagnostics.
- The context cancels: once it is done, the CLI running is killed (it
  leaves no file behind: the engine spools to unnamed temporary files), and
  `Rows.Err` and `Open` return its error. That is the only timeout.
- The book and its rows are closed when the function returns, however it
  returns. Using them after gives `ErrClosed`. The error your function
  returns is `Open`'s error, the result then the zero `Result`; so is the
  first error the book gave it, even if it went on (a CLI that cannot be
  started, the context done, a negative index). A panic propagates, the
  book closed first.
- `result.Value` is the function's value on success only. To keep the rows
  read before a problem stopped the reading, collect them in a variable
  outside the function.
- The result is successful when nothing stopped the call and no diagnostic
  is an error, as `xlsx-graft read`'s `ok`. Nothing leaves your function
  early: a sheet refused reads no rows (an unreadable workbook lists no
  sheets), and `result.Error.Code` says why (`sheet_not_found`,
  `sheet_ambiguous`, `sheet_not_worksheet`, `sheet_unreadable`,
  `workbook_unreadable`, `exit_status` when the CLI failed, a file that
  cannot be opened among them, ...). A problem inside the sheet stops its
  rows; its diagnostic says what and where.
- The first `Sheets()` (kept for the next) and each sheet's `Rows()` runs
  the CLI, which opens the file again: a file changed in between is read as it is then. The
  problems of opening it, which each run finds again, are kept once. A row
  value this package cannot give (`datetime_unrepresentable`,
  `unknown_value`) stops that run too, so it reports none of them.
- A `Book` may be used from several goroutines; each `Rows` from one at a
  time.

| Cell | Go |
| --- | --- |
| empty | `nil` |
| string | `string` |
| number | `float64` |
| boolean | `bool` |
| date | `xlsxgraft.Date` (`Year`, `Month`, `Day`) |
| time of day | `xlsxgraft.TimeOfDay` (`Hour`, `Minute`, `Second`, `Millisecond`) |
| date-time | `time.Time`, the wall-clock time in `WithLocation` (UTC by default) |
| elapsed time | `time.Duration`, not wrapped at a day |
| error | `xlsxgraft.CellError` (`Text`, such as `"#N/A"`) |

A workbook's dates and times are wall-clock times with no zone, so a
date-time is placed in the location given. One the location cannot place,
as one daylight saving skips or has twice, stops the read with
`datetime_unrepresentable`, where `time.Date` would move it without a word;
so does an elapsed time beyond a `time.Duration`'s 292 years. A date alone
and a time of day are not `time.Time`s, which would put them at a midnight
or on a day the workbook never gave; each prints in its ISO 8601 form
(`2024-01-31`, `18:00:00.000`).

## Messages and their `Detail`

A `Diagnostic`'s `Message` is one short line. When it quotes a path, a sheet
name you gave, a location's name, the operating system's words or the CLI's
stderr and cuts the text or takes a character from it, `Detail` is the same
message with the text whole, line feeds and control characters included;
otherwise `Detail` is `""`. So `cmp.Or(d.Detail, d.Message)` is all there is to
show:

```go
if result.Error != nil {
	// %q escapes a line feed and what a terminal would act on.
	fmt.Fprintf(os.Stderr, "%s: %q\n", result.Error.Code, cmp.Or(result.Error.Detail, result.Error.Message))
}
```

Log `Message`: it is one line. `Detail` keeps line feeds and control characters,
and `%v` of a `Diagnostic` prints it too, so escape them before you write them to
a log or a terminal.

`Detail` has no limit of its own: it is as long as the path, the name or the
operating system's sentence it quotes or, for `exit_status`, what the CLI wrote
to stderr. It is always valid UTF-8. A file that `Open` cannot open is an
`exit_status`: with a long path, the reason can be in `Detail` alone, as it can
for a temporary file that cannot be written (`io`). What a message quotes from
the workbook or from the CLI's output (`invalid_output`, `unknown_value`) stays
cut, with no `Detail`. The engine's own diagnostics in `result.Diagnostics` have
none (`Args["detail"]` of some codes is another thing, the workbook's words); the
one a failed `Version` puts there is this package's own, and can have one.

## The engine's version

```go
result, err := xlsxgraft.Version()
if err != nil {
	log.Fatal(err)
}
if result.Success {
	fmt.Println(result.Value)
} else {
	for _, d := range result.Diagnostics {
		fmt.Fprintf(os.Stderr, "%s: %s\n", d.Code, d.Message)
	}
}
```

Calls return a `Result` rather than an error. The errors `Open` returns
are your function's own, a CLI that is missing or cannot be started
(`*CLINotFoundError`), a context done and a negative sheet index; a book
used after its function gives `ErrClosed`, which `Open` never returns.

## Where the engine CLI comes from

The package never downloads anything. It runs the first of:

1. the path in `XLSX_GRAFT_CLI` (an empty value counts as unset)
2. the path passed, as in `xlsxgraft.Version(xlsxgraft.WithCLI("/path/to/xlsx-graft"))`
3. `xlsx-graft` (or `xlsx-graft.exe`) on `PATH`

A name with no directory in it, in `XLSX_GRAFT_CLI` or passed, is looked up
on `PATH` by `os/exec`. On Windows the CLI is an `.exe`: one with no
extension, set or passed, gets `.exe` added.

On Linux the CLI of a release needs glibc 2.36 or newer; it does not run on
Alpine (musl).

## Verifying a workbook

```go
verifier, err := xlsxgraft.NewVerifier(map[string]any{"maxFormulaBytes": 32768})
if err != nil {
	log.Fatal(err)
}
result, err := verifier.Verify(ctx, "book.xlsx", xlsxgraft.VerifyRules{
	Targets:    []string{"excel >= 2016"},
	AllowParts: []string{"macro"},
})
if err != nil {
	log.Fatal(err)
}
fmt.Println(result.Success)
for _, d := range result.Diagnostics {
	fmt.Fprintf(os.Stderr, "%s %s: %s\n", d.Severity, d.Code, d.Message)
}
if result.Error != nil {
	fmt.Fprintf(os.Stderr, "%s: %s\n", result.Error.Code, result.Error.Message)
}
```

- `NewVerifier(policy, opts...)` takes the host's limits and rules as a
  `map[string]any`. The keys are the engine's, in camelCase (`maxEntries`,
  `failOn`, `forbid`), and are not changed, so the same policy file as the
  CLI's `--policy` works once `json.Unmarshal` reads it into a map. A `nil` map
  is the engine's defaults. The policy is not checked there: the engine checks
  it at the first `Verify`, and a policy it does not take fails every result
  with `policy_invalid` diagnostics. A map that cannot be written as JSON (NaN,
  an infinity, a channel, a function) is an error of `NewVerifier`, as is a CLI
  that cannot be found (`*CLINotFoundError`, found as `Open` finds it). The
  verifier keeps the JSON of the policy as it is when `NewVerifier` runs. A
  string of the policy that is not UTF-8 is written as U+FFFD (`json.Marshal`
  does), and the engine judges the text it gets.
- `Verify(ctx, path, rules)` and `VerifyBytes(ctx, data, rules)` add the rules
  of the call, a `VerifyRules`, each field optional: `Targets`, `BestEffort`,
  `AllowFunctions`, `AllowParts` (slices of strings) and `FailOn` (`"warn"` to
  fail on a warning too). Nothing is checked here: a fault of the rules is a
  `rules_invalid` or `target_invalid` diagnostic, and the workbook is not
  opened.
- The result is a success when the engine's `ok` is true: no error diagnostic,
  and with `FailOn` `"warn"` (the call's or the policy's) no warning either, so
  a result can fail with no error diagnostic. `result.Value` is always empty;
  `result.Diagnostics` has what was found. `result.Error` is set when a file
  cannot be read (`io`, the workbook or a temporary file), when the path is
  empty or the path or a rule holds a NUL (`invalid_arg`, the CLI is not run),
  or when the CLI gave no result (`exit_status`, `invalid_output`). A `FailOn`
  other than `"error"` or `"warn"` and a rule that is not UTF-8 are refused by
  the CLI, so they are an `exit_status`.
- Each call writes a temporary file of its own for the policy, and for the data
  of `VerifyBytes`, that only your user may read, and removes it when the call
  returns. Changing `data` once the SDK has written the file has no effect,
  even while the call runs.
- The error beside the result is a `*CLINotFoundError` (the CLI cannot be
  started) or the context's error (the CLI was killed); the result is then
  empty.
- A `Verifier` does not change once it is made: share one between goroutines,
  and call it from them at once.

## Viewing a workbook

```go
viewer, err := xlsxgraft.NewViewer()
if err != nil {
	log.Fatal(err)
}
tree, err := viewer.Tree(ctx, "book.xlsx")
if err != nil {
	log.Fatal(err)
}
if tree.Value != nil {
	for _, part := range tree.Value.Parts {
		fmt.Println(part.Name)
	}
}
grid, err := viewer.DescribeSheet(ctx, "book.xlsx", xlsxgraft.SheetRequest{
	Sheet:   "Data",
	Range:   "A1:H50",
	MaxRows: 20,
})
if err != nil {
	log.Fatal(err)
}
if grid.Value != nil {
	for _, row := range grid.Value.Rows {
		for _, cell := range row.Cells {
			fmt.Println(cell.Ref, cell.Value)
		}
	}
}
```

- `NewViewer(opts...)` takes no policy: a view reads a workbook under the CLI's
  default limits, and gives no text form (that is for the CLI and the MCP
  server). The CLI is found as `Open` finds it; a CLI that cannot be found is a
  `*CLINotFoundError`. A `Viewer` does not change once it is made: share one
  between goroutines, and call it from them at once.
- `Tree(ctx, path)` and `TreeBytes(ctx, data)` list the parts of the package
  and the relationships between them, a `*Tree` of `Tree`, `TreePart`,
  `TreeRelationship` and `TreeTarget`. `DescribeSheet(ctx, path, request)` and
  `DescribeSheetBytes(ctx, data, request)` show the cells of one sheet, a
  `*Grid` of `Grid`, `GridTruncated`, `GridRow` and `GridCell`; its `Sheet` is
  a `*SheetInfo`. Each field is a key of the CLI's JSON, in Go's naming (`ID`),
  a value the JSON may make `null` is a pointer, and a size is a `uint64`.
  A cell's `Value` is a `string`, a `bool`, an `int64` for a number written as
  an integer that fits in an `int64` (`90000`, an elapsed time's milliseconds),
  or a `float64` for any other (`2.0`, and an integer that does not fit). Names and text are made for display (control characters
  removed, long text cut), so they are not exact: read the rows with `Open` for
  exact values.
- A `SheetRequest` has `Sheet` (a name), `SheetIndex` (a `*int`), `Range`,
  `MaxRows` and `MaxColumns`, each optional. A zero value (an empty string, a
  `nil` pointer, `0`) is not passed, so `MaxRows: 0` is the CLI's default of
  100 rows. This package checks a value only for a NUL, and the path also
  for being empty (`invalid_arg`); the CLI judges the rest. A request the CLI
  refuses (a range that is not an A1 range, a count out of its bounds, a name
  and an index together) is an `*InvalidRequestError` beside an empty result,
  whose `Message` is the CLI's reason, naming the CLI's options (`--range`).
- The result is a success when the engine's `ok` is true, and its `Value` is
  there also when it is not: a workbook that cannot be read gives a `*Tree` of
  the parts that were read, perhaps none, and a sheet that is not found gives
  a `*Grid` whose `Sheet` is `nil`.
  `Value` is `nil` only when this package did not get one: `result.Error` is
  `exit_status`, `invalid_output`, `invalid_arg` (the path is empty, or a
  path, a sheet name or a range holds a NUL; the CLI is not run), or `io` for a
  temporary file that could not be written. The zero result returned beside a
  non-nil error also has a `nil` `Value`. A file that cannot be opened is an
  `io` error with a `Value`.
- A path that is not UTF-8 is given to the CLI as it is. The `Bytes` calls
  write the data to a temporary file of the call's own, that only your user
  may read, and remove it when the call returns.
- The error beside the result is a `*CLINotFoundError` (the CLI cannot be
  started), the context's error (the CLI was killed) or an
  `*InvalidRequestError` (`DescribeSheet` and `DescribeSheetBytes` only); the
  result is then empty.

## Writing a workbook

The examples are functions of a file that imports the package as `xlsxgraft`,
as [above](#reading-a-sheets-rows).

```go
// createReport writes a workbook of one sheet to the file output.
func createReport(ctx context.Context, output string) error {
	writer, err := xlsxgraft.NewWriter(nil)
	if err != nil {
		return err
	}
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.Style("Head", xlsxgraft.StyleFormat{Font: map[string]any{"bold": true}}); err != nil {
			return err
		}
		if err := session.Style("Day", xlsxgraft.StyleFormat{NumberFormat: new("yyyy-mm-dd")}); err != nil {
			return err
		}
		if err := session.AddSheet("Report", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		if err := session.FreezePanes("Report", 1, 0); err != nil {
			return err
		}
		return session.Rows("Report", xlsxgraft.RowsOf(
			[]any{xlsxgraft.Cell{Value: "Item", Style: "Head"}, xlsxgraft.Cell{Value: "Day", Style: "Head"}, xlsxgraft.Cell{Value: "Total", Style: "Head"}},
			[]any{"a", xlsxgraft.Date{Year: 2026, Month: time.January, Day: 15}, 1200},
			[]any{"b", xlsxgraft.Date{Year: 2026, Month: time.January, Day: 16}, 980.5},
			[]any{"Sum", nil, xlsxgraft.Formula{Text: "SUM(C2:C3)", Result: 2180.5}},
		), xlsxgraft.RowsOptions{Columns: []xlsxgraft.Column{{}, {Style: new("Day")}}})
	})
	if err != nil {
		return err
	}
	return failure(result)
}
```

`Create` calls your function with a session. When the function returns nil, the
engine verifies the workbook and saves it. When it returns an error, nothing is
saved and `Create` returns that error.

**A nil error does not mean that the workbook was saved.** What the engine
refuses, such as a sheet name that is taken, is in the `Result`, so check both.
The examples do it with this function:

```go
// failure is nil when the call worked, and else says why it did not.
func failure[T any](result xlsxgraft.Result[T]) error {
	if result.Success {
		return nil
	}
	reasons := []string{"xlsx-graft failed"}
	if result.Error != nil {
		reasons = append(reasons, result.Error.Code+": "+result.Error.Message)
	}
	for _, d := range result.Diagnostics {
		reasons = append(reasons, d.Code+": "+d.Message)
	}
	return errors.New(strings.Join(reasons, "\n"))
}
```

The examples below take a `*Writer`. One is enough for a program: it does not
change once it is made, and goroutines may share it. `NewWriter` takes the policy
and the options that `NewVerifier` does. `WriteCreateOptions` holds the default
font and row height, the dates of the workbook's properties and the rules, a
`VerifyRules`.

### Rows from a database

Rows that are read from somewhere are a function that yields them, one at a time
(an `iter.Seq2[WriteRow, error]`). The memory used does not grow with the number
of rows.

```go
// exportOrders writes the orders of db to the file output.
func exportOrders(ctx context.Context, writer *xlsxgraft.Writer, db *sql.DB, output string) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.Style("Time", xlsxgraft.StyleFormat{NumberFormat: new("yyyy-mm-dd hh:mm")}); err != nil {
			return err
		}
		if err := session.AddSheet("Orders", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		if err := session.Rows("Orders", xlsxgraft.RowsOf([]any{"Item", "Ordered at", "Total"}), xlsxgraft.RowsOptions{}); err != nil {
			return err
		}
		records, err := db.QueryContext(ctx, "SELECT item, ordered_at, total FROM orders ORDER BY id")
		if err != nil {
			return err
		}
		defer records.Close()
		return session.Rows("Orders", func(yield func(xlsxgraft.WriteRow, error) bool) {
			for records.Next() {
				var item string
				var orderedAt time.Time
				var total sql.NullFloat64
				if err := records.Scan(&item, &orderedAt, &total); err != nil {
					yield(xlsxgraft.WriteRow{}, err)
					return
				}
				cells := []any{item, orderedAt, nil}
				if total.Valid {
					cells[2] = total.Float64
				}
				if !yield(xlsxgraft.WriteRow{Cells: cells}, nil) {
					return
				}
			}
			if err := records.Err(); err != nil {
				yield(xlsxgraft.WriteRow{}, err)
			}
		}, xlsxgraft.RowsOptions{Columns: []xlsxgraft.Column{{}, {Style: new("Time")}}})
	})
	if err != nil {
		return err
	}
	return failure(result)
}
```

- Yield `records.Err()` after the loop. Without it, a query that broke off in the
  middle is saved as if it were whole.
- Defer `records.Close()` before you call `session.Rows`, not in the function
  that yields: that function is not called when the session has already stopped.
- `Rows` writes to a sheet the session added. A later call goes on below the rows
  of the one before.

### Editing a workbook

```go
// editReport changes the workbook of createReport and writes it to output.
func editReport(ctx context.Context, writer *xlsxgraft.Writer, input, output string) error {
	result, err := writer.Open(ctx, input, output, xlsxgraft.WriteOpenOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.Style("Money", xlsxgraft.StyleFormat{NumberFormat: new("#,##0.00")}); err != nil {
			return err
		}
		if err := session.Cell("Report", "C2", 1300, xlsxgraft.CellOptions{}); err != nil {
			return err
		}
		if err := session.StyleCell("Report", "C4", "Money", xlsxgraft.StyleCellOptions{}); err != nil {
			return err
		}
		return session.AppendRows("Report", xlsxgraft.RowsOf([]any{"Checked", true}), xlsxgraft.RowsOptions{})
	})
	if err != nil {
		return err
	}
	return failure(result)
}
```

- `input` and `output` may be the same file. It is replaced whole, or not at all.
- `Cell` writes the value and keeps the format the cell had. `StyleCell` writes
  the format and keeps the value.
- On a sheet the workbook had, `AppendRows` writes below its last row and
  `ReplaceRows` in place of its rows. `Rows` is only for a sheet the session
  added.
- Excel calculates the formulas when it opens the workbook. Until it has saved
  the workbook, reading it gives the result each formula had before, or the
  `Result` of a `Formula` you wrote, and `nil` when there is none. When the
  rules name an application other than Excel, all the results are removed.

### A table, a filter, links and notes

```go
// addSales writes a sheet with a table, a link and a note to the file output.
func addSales(ctx context.Context, writer *xlsxgraft.Writer, output string) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.AddSheet("Sales", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		if err := session.AddTable("Sales", "Sales", "A1", []string{"Item", "Amount"}, xlsxgraft.TableOptions{}); err != nil {
			return err
		}
		if err := session.Rows("Sales", xlsxgraft.RowsOf([]any{"tea", 3}, []any{"coffee", 5}), xlsxgraft.RowsOptions{}); err != nil {
			return err
		}
		link := xlsxgraft.HyperlinkOptions{URL: new("https://example.com/tea"), Tooltip: new("About tea")}
		if err := session.Hyperlink("Sales", "A2", link); err != nil {
			return err
		}
		return session.Note("Sales", "B2", "Check the amounts", xlsxgraft.NoteOptions{Author: new("Kim")})
	})
	if err != nil {
		return err
	}
	return failure(result)
}
```

- Call `AddTable` before the rows of the table on a sheet the session added.
  Without `LastRow` the table ends at the last row the sheet has when the
  workbook is saved, whatever its columns, and at least at the row below the
  header: give it when something else is below the table. A `LastRow` that is
  given is at least the row below the header row. A `TableStyle` of `none` is no
  style; nil is `TableStyleMedium2`.
- `AutoFilter` gives a sheet the filter buttons of a range, and
  `RemoveAutoFilter` removes the filter it has.
- `Hyperlink` adds a link to a cell or a range, or replaces the link of the same
  range. It takes one of `URL`, `Target` (a `*HyperlinkTarget`: a sheet and, if
  wanted, a cell or a range of it) and `DefinedName`, and writes no text and no
  format. A link that shares a cell with another and has not the same range is
  refused when the workbook is saved (`hyperlink_overlap`).
- `Note` replaces the note of the cell.

### Copying the rows of another workbook

Call `Create` outside and `Open` inside its function:

```go
// copyRows writes the rows of the first sheet of input to a new workbook.
func copyRows(ctx context.Context, writer *xlsxgraft.Writer, input, output string) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.AddSheet("Copy", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		read, err := xlsxgraft.Open(ctx, input, func(book *xlsxgraft.Book) (any, error) {
			rows := book.SheetAt(0).Rows()
			defer rows.Close()
			return nil, session.Rows("Copy", func(yield func(xlsxgraft.WriteRow, error) bool) {
				for rows.Next() {
					row := rows.Row()
					if !yield(xlsxgraft.WriteRow{Number: &row.Number, Cells: row.Values}, nil) {
						return
					}
				}
				if err := rows.Err(); err != nil {
					yield(xlsxgraft.WriteRow{}, err)
				}
			}, xlsxgraft.RowsOptions{})
		})
		if err != nil {
			return err
		}
		return failure(read)
	})
	if err != nil {
		return err
	}
	return failure(result)
}
```

- Return an error when the `Result` of `Open` is not a success, as `failure(read)`
  does. A problem in the workbook read ends its rows early and `rows.Err()` is
  nil then: without the check, a part of the rows is saved as if it were all.
- The values are copied without their formats, so give a column of dates a style.

### A workbook in memory

`CreateBytes` returns the workbook in the result, and `OpenBytes` also takes the
workbook to edit as bytes. Here an HTTP handler sends one:

```go
// download answers a request with a new workbook.
func download(writer *xlsxgraft.Writer) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		result, err := writer.CreateBytes(r.Context(), xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
			if err := session.AddSheet("Data", xlsxgraft.AddSheetOptions{}); err != nil {
				return err
			}
			return session.Rows("Data", xlsxgraft.RowsOf([]any{"a", 1}, []any{"b", 2}), xlsxgraft.RowsOptions{})
		})
		if err == nil {
			err = failure(result)
		}
		if err != nil {
			log.Print(err)
			http.Error(w, "the workbook could not be made", http.StatusInternalServerError)
			return
		}
		w.Header().Set("Content-Type", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
		w.Header().Set("Content-Disposition", `attachment; filename="data.xlsx"`)
		if _, err := w.Write(result.Value.Workbook); err != nil {
			log.Print(err)
		}
	}
}
```

### The error and the result

- The **error** is yours or the program's: the error your function returned, a
  mistake in an argument, an error the rows yielded, `ctx`'s error, or a CLI that
  cannot be started (`*CLINotFoundError`).
- The session keeps the first error of its methods. The later ones then do
  nothing and return the same error, and nothing is saved, even when your function
  drops the error and returns nil: `Create` returns it.
- The **`Result`** is the engine's answer. `Success` is true when the workbook was
  saved. `Diagnostics` say what was refused, and also hold warnings of a workbook
  that was saved. `Error` is set for a file that cannot be read or written, among
  others.
- When the engine refuses something, the session stops: the methods return nil and
  write nothing more. `session.Stopped()` tells you, so that you can end early.
- `Value.Stop` says where, and is nil when the engine stopped at no call.
  `Call` is the number of the method call, from 0, `Stopped()` not counted.
  `Item` is the number of the row given to that call, from 0, and nil when the
  fault is not at a row. `Value` is nil when the engine gave no result.

```go
// createDays writes days, each like "2026-01-15", and names the one refused.
func createDays(ctx context.Context, writer *xlsxgraft.Writer, output string, days []string) error {
	var rows [][]any
	for _, day := range days {
		rows = append(rows, []any{day})
	}
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.Style("Day", xlsxgraft.StyleFormat{NumberFormat: new("yyyy-mm-dd")}); err != nil {
			return err
		}
		if err := session.AddSheet("Days", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		columns := []xlsxgraft.Column{{Type: new("date"), Style: new("Day")}}
		return session.Rows("Days", xlsxgraft.RowsOf(rows...), xlsxgraft.RowsOptions{Columns: columns})
	})
	if err != nil {
		return err
	}
	if result.Value != nil && result.Value.Stop != nil && result.Value.Stop.Item != nil {
		return fmt.Errorf("the day %q: %w", days[*result.Value.Stop.Item], failure(result))
	}
	return failure(result)
}
```

### Cells

| Go | Cell |
| --- | --- |
| `nil` | in a row, no cell; `Cell` empties the cell |
| `string`, `bool`, any integer type, `float64`, `float32` | the value |
| `xlsxgraft.Text` | a string, also in a column with a `Type` |
| `xlsxgraft.Date`, `xlsxgraft.TimeOfDay` | a date, a time of day |
| `time.Time` | a date-time, the clock time in its own location |
| `time.Duration` | an elapsed time |
| `xlsxgraft.CellError` | an error value, such as `#N/A` |
| `xlsxgraft.Cell` | a value with a style |
| `xlsxgraft.Formula` | a formula, without the leading `=` |
| `map[string]any` | a cell by the engine's names, as in [rows-json](../../engine/reference/pages/rows-json.md) |

- **A date or a time needs a style with a `NumberFormat`.** A workbook stores it
  as a number, and without such a format it is shown, and read back, as one.
- No other type is converted: a `[]byte`, a pointer such as `*string`, a
  `sql.NullString`, a decimal type and a type of your own are errors. Convert
  them yourself: `string(b)`, `*p` when `p` is not nil, or a decimal as its
  `float64` or its text.
- A string stays text, also when it looks like a number or a formula, unless
  its column has a `Type`: it is then read as that type, or refused. The engine
  refuses an integer past 2^53, so write a long ID as a string.
- A string longer than 32,767 UTF-16 code units is cut to that length, and the
  workbook is saved: `Success` is true, with the warning `cell_truncated` in
  `Diagnostics`. To save nothing instead, set `Rules:
  xlsxgraft.VerifyRules{FailOn: "warn"}` in the options; any other warning then
  fails the call too.

### Optional fields

An optional number or string of a method of the session is a pointer, and nil
leaves it out. `new` takes a value: `xlsxgraft.AddSheetOptions{Position:
new(1)}` puts the sheet first. Any other value is sent, so `new(0)` is refused,
as positions count from 1. An optional map or slice is left out when it is nil,
and a bool when it is false. `Created` and `Modified` are left out when they
are the zero time, without an error, so check the error of `time.Parse`.

### Contexts, waiting and goroutines

- `ctx` is the only time limit: give one with `context.WithTimeout`. When it is
  done, the CLI is killed and the call returns `ctx`'s error.
- Killed while it saves, the CLI may already have replaced the output, although you
  get an error. So look at the output before you run the session again. It may also
  leave a file `.xlsx-graft-*` in the output's folder.
- The package cannot end a wait inside your function. A function of rows that
  waits must watch `ctx.Done()` itself, as here:

```go
// writeReadings writes what comes through readings until it is closed.
func writeReadings(ctx context.Context, writer *xlsxgraft.Writer, output string, readings <-chan float64) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.AddSheet("Readings", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		return session.Rows("Readings", func(yield func(xlsxgraft.WriteRow, error) bool) {
			for {
				select {
				case <-ctx.Done():
					yield(xlsxgraft.WriteRow{}, ctx.Err())
					return
				case reading, open := <-readings:
					if !open || !yield(xlsxgraft.WriteRow{Cells: []any{reading}}, nil) {
						return
					}
				}
			}
		}, xlsxgraft.RowsOptions{})
	})
	if err != nil {
		return err
	}
	return failure(result)
}
```

- A closed channel ends the rows as if they were all. A sender that can fail
  must send its error too, for the function of rows to yield.
- `writeReadings` may return before the channel is closed, when something
  fails. The goroutine that sends must not wait for ever then: give it a
  context that you cancel once `writeReadings` returned, and let it select on
  that context's `Done()` as it sends.
- A function of rows that calls an API for each page can ask
  `session.Stopped()` before the next call: it is true once `ctx` is done. It
  does not tell there that the engine refused a row. That is known only once
  the rows given so far were sent, 64 KiB at a time, and `yield` then returns
  false.
- The methods of a session may be called from several goroutines. Wait for all of
  them before your function returns: the workbook is saved without what comes
  later.
- While a row method (`Rows`, `AppendRows`, `ReplaceRows`) reads its rows, the
  session takes no other op, on any sheet. One called then returns
  `ErrRowsUnfinished`, and nothing is saved.

### Two sheets from one source

A session reads the rows of one call at a time, so to fill two sheets from one
source, write batches by turns. Use batches of some hundreds of rows, as each
call waits for the engine:

```go
type order struct {
	Item string
	Paid bool
}

// splitOrders writes the paid orders to one sheet and the others to another.
// fetch gives one page of orders, and none after the last page.
func splitOrders(ctx context.Context, writer *xlsxgraft.Writer, output string, fetch func(ctx context.Context, page int) ([]order, error)) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		for _, sheet := range []string{"Paid", "Unpaid"} {
			if err := session.AddSheet(sheet, xlsxgraft.AddSheetOptions{}); err != nil {
				return err
			}
		}
		for page := 1; !session.Stopped(); page++ {
			orders, err := fetch(ctx, page)
			if err != nil {
				return err
			}
			if len(orders) == 0 {
				return nil
			}
			var paid, unpaid [][]any
			for _, o := range orders {
				if o.Paid {
					paid = append(paid, []any{o.Item})
				} else {
					unpaid = append(unpaid, []any{o.Item})
				}
			}
			if err := session.Rows("Paid", xlsxgraft.RowsOf(paid...), xlsxgraft.RowsOptions{}); err != nil {
				return err
			}
			if err := session.Rows("Unpaid", xlsxgraft.RowsOf(unpaid...), xlsxgraft.RowsOptions{}); err != nil {
				return err
			}
		}
		return nil
	})
	if err != nil {
		return err
	}
	return failure(result)
}
```

### Ops by the engine's names

`RawOp` writes an op as the engine's reference describes it
([workbook](../../engine/reference/pages/write-ops-workbook.md),
[content](../../engine/reference/pages/write-ops-content.md),
[tables and filters](../../engine/reference/pages/write-ops-tables.md),
[links and notes](../../engine/reference/pages/write-ops-links.md)). An op that has no
method is written with it. This runs the ops of a JSON file:

```go
// runOps writes the ops that input holds, JSON objects one after the other.
func runOps(session *xlsxgraft.WriteSession, input io.Reader) error {
	ops := json.NewDecoder(input)
	ops.UseNumber()
	for {
		var op map[string]any
		if err := ops.Decode(&op); err == io.EOF {
			return nil
		} else if err != nil {
			return err
		}
		if err := session.RawOp(op); err != nil {
			return err
		}
	}
}
```

Leave out `create`, `open` and `save`: the `Writer` sends them itself.

The other methods (merged cells, column widths, sheet order, defined names,
protection) and the limits of each are in the package's documentation, such as
`go doc github.com/kengos/xlsx-graft/sdk/go.WriteSession.Merge`. A session
writes rows to at most 8 sheets. The rules all the SDKs share are in
[docs/sdk.md](../../docs/sdk.md#writing-in-an-sdk).

## Development

Everything runs in Docker through `make` at the repository root; you need no
Go installed. See [docs/sdk.md](../../docs/sdk.md).

```sh
make sdk:verify:go
```
