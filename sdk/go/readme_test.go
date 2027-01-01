package xlsxgraft_test

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"errors"
	"io"
	"log"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"reflect"
	"regexp"
	"strings"
	"testing"
	"time"

	xlsxgraft "github.com/kengos/xlsx-graft/sdk/go"
)

// The examples of the README's section "Writing a workbook"
// (readme_examples_test.go) against the real CLI, which the gate names in
// XLSX_GRAFT_CLI: that they are the README's, and the workbook or the error each
// gives.

func TestTheReadmeHoldsTheExamplesThatRun(t *testing.T) {
	readme, source := text(t, "README.md"), text(t, "readme_examples_test.go")
	_, section, found := strings.Cut(readme, "\n## Writing a workbook\n")
	if !found {
		t.Fatal("the README has no section `## Writing a workbook`")
	}
	section, _, _ = strings.Cut(section, "\n## ")
	_, examples, found := strings.Cut(source, "\n// --- the README's code blocks ---\n\n")
	if !found {
		t.Fatal("readme_examples_test.go has no line that starts the code blocks")
	}

	// The fences come in pairs, so what is not Go is seen by its opening one.
	fences := regexp.MustCompile("(?m)^[ \t]*(```|~~~).*$").FindAllStringIndex(section, -1)
	if len(fences) == 0 || len(fences)%2 != 0 {
		t.Fatalf("the section has %d code fences", len(fences))
	}
	var blocks []string
	for i := 0; i < len(fences); i += 2 {
		if opening := section[fences[i][0]:fences[i][1]]; opening != "```go" {
			t.Errorf("a code block of the section opens with %q, not ```go: it does not run", opening)
		}
		blocks = append(blocks, section[fences[i][1]+1:fences[i+1][0]])
	}
	if got := strings.Join(blocks, "\n"); got != examples {
		was, is := strings.Split(examples, "\n"), strings.Split(got, "\n")
		line := 0
		for line < len(was) && line < len(is) && was[line] == is[line] {
			line++
		}
		t.Errorf("the README's code blocks are not those of readme_examples_test.go. The first line that differs:\nREADME: %q\ntest:   %q",
			strings.Join(is[line:min(line+1, len(is))], ""), strings.Join(was[line:min(line+1, len(was))], ""))
	}
}

func text(t *testing.T, name string) string {
	t.Helper()
	data, err := os.ReadFile(name)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

func newWriter(t *testing.T) *xlsxgraft.Writer {
	t.Helper()
	writer, err := xlsxgraft.NewWriter(nil)
	if err != nil {
		t.Fatal(err)
	}
	return writer
}

// output is the path of a workbook to write, in a folder of its own.
func output(t *testing.T) string {
	t.Helper()
	return filepath.Join(t.TempDir(), "out.xlsx")
}

// wrote reports an example that failed, or whose workbook at path is not want.
func wrote(t *testing.T, err error, path string, want ...string) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
	if got := xlsxgraft.Contents(t, path); !reflect.DeepEqual(got, want) {
		t.Errorf("got  %q\nwant %q", got, want)
	}
}

// savedNothing reports a file in the folder of path.
func savedNothing(t *testing.T, path string) {
	t.Helper()
	if files, err := os.ReadDir(filepath.Dir(path)); err != nil || len(files) != 0 {
		t.Errorf("the folder of the output holds %v, %v", files, err)
	}
}

func TestReadmeCreatesAndEditsAReport(t *testing.T) {
	path := output(t)
	wrote(t, createReport(t.Context(), path), path,
		"Report: 1[Item Day Total] 2[a 2026-01-15 1200] 3[b 2026-01-16 980.5] 4[Sum <nil> 2180.5]")
	xlsxgraft.Holds(t, path, xlsxgraft.SheetPath(t, path, "Report"), `ySplit="1"`, `<f>SUM(C2:C3)</f>`)
	xlsxgraft.Holds(t, path, "xl/styles.xml", `<b/>`)

	// The formula has its old result: only Excel calculates it.
	edited := output(t)
	wrote(t, editReport(t.Context(), newWriter(t), path, edited), edited,
		"Report: 1[Item Day Total] 2[a 2026-01-15 1300] 3[b 2026-01-16 980.5] 4[Sum <nil> 2180.5] 5[Checked true]")
	xlsxgraft.Holds(t, edited, xlsxgraft.SheetPath(t, edited, "Report"), `<f>SUM(C2:C3)</f>`, `<c r="C4" s="3">`)
	// The number format 4 is `#,##0.00`, one of the formats every workbook has.
	xlsxgraft.Holds(t, edited, "xl/styles.xml", `<xf numFmtId="4" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs>`)

	wrote(t, editReport(t.Context(), newWriter(t), path, path), path, xlsxgraft.Contents(t, edited)...)
}

func TestReadmeExportsTheRowsOfADatabase(t *testing.T) {
	at := time.Date(2026, time.January, 15, 9, 30, 0, 0, time.UTC)
	orders := &table{rows: [][]driver.Value{{"a", at, 12.5}, {"b", at.Add(time.Hour), nil}}}
	path := output(t)
	wrote(t, exportOrders(t.Context(), newWriter(t), orders.open(t), path), path,
		"Orders: 1[Item Ordered at Total] 2[a 2026-01-15 09:30:00 +0000 UTC 12.5] 3[b 2026-01-15 10:30:00 +0000 UTC]")
	if orders.closed != 1 {
		t.Errorf("the records were closed %d times", orders.closed)
	}
}

func TestReadmeSavesNothingWhenTheQueryBreaksOff(t *testing.T) {
	broken := errors.New("connection lost")
	orders := &table{rows: [][]driver.Value{{"a", time.Now(), 12.5}}, end: broken}
	path := output(t)
	if err := exportOrders(t.Context(), newWriter(t), orders.open(t), path); !errors.Is(err, broken) {
		t.Errorf("got %v, want %v", err, broken)
	}
	savedNothing(t, path)
	if orders.closed != 1 {
		t.Errorf("the records were closed %d times", orders.closed)
	}
}

func TestReadmeAddsATableALinkAndANote(t *testing.T) {
	path := output(t)
	wrote(t, addSales(t.Context(), newWriter(t), path), path, "Sales: 1[Item Amount] 2[tea 3] 3[coffee 5]")
	xlsxgraft.Holds(t, path, "xl/tables/table1.xml", `name="Sales"`)
	xlsxgraft.Holds(t, path, "xl/comments1.xml", `Check the amounts`, `Kim`)
	xlsxgraft.Holds(t, path, xlsxgraft.SheetPath(t, path, "Sales"), `<hyperlink ref="A2"`)
}

func TestReadmeCopiesTheRowsOfAnotherWorkbook(t *testing.T) {
	report, path := output(t), output(t)
	if err := createReport(t.Context(), report); err != nil {
		t.Fatal(err)
	}
	// Without a style, a date is read back as its number.
	wrote(t, copyRows(t.Context(), newWriter(t), report, path), path,
		"Copy: 1[Item Day Total] 2[a 46037 1200] 3[b 46038 980.5] 4[Sum <nil> 2180.5]")

	missing := output(t)
	err := copyRows(t.Context(), newWriter(t), filepath.Join(t.TempDir(), "none.xlsx"), missing)
	if err == nil || !strings.HasPrefix(err.Error(), "xlsx-graft failed\n") {
		t.Errorf("a workbook that is not there gave %v", err)
	}
	savedNothing(t, missing)
}

func TestReadmeAnswersARequestWithAWorkbook(t *testing.T) {
	handler := download(newWriter(t))

	answer := httptest.NewRecorder()
	handler(answer, httptest.NewRequest(http.MethodGet, "/", nil))
	if answer.Code != http.StatusOK {
		t.Fatalf("status %d: %s", answer.Code, answer.Body)
	}
	path := output(t)
	wrote(t, os.WriteFile(path, answer.Body.Bytes(), 0o600), path, "Data: 1[a 1] 2[b 2]")

	var logged strings.Builder
	log.SetOutput(&logged)
	defer log.SetOutput(os.Stderr)
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	answer = httptest.NewRecorder()
	handler(answer, httptest.NewRequestWithContext(ctx, http.MethodGet, "/", nil))
	if answer.Code != http.StatusInternalServerError || !strings.Contains(logged.String(), context.Canceled.Error()) {
		t.Errorf("a request that ended gave the status %d and logged %q", answer.Code, &logged)
	}
}

func TestReadmeNamesTheDayTheEngineRefuses(t *testing.T) {
	path := output(t)
	wrote(t, createDays(t.Context(), newWriter(t), path, []string{"2026-01-15", "2026-01-16"}), path,
		"Days: 1[2026-01-15] 2[2026-01-16]")

	refused := output(t)
	err := createDays(t.Context(), newWriter(t), refused, []string{"2026-01-15", "2026/01/16"})
	const want = "the day \"2026/01/16\": xlsx-graft failed\nop_invalid: the op has a text that is not written as YYYY-MM-DD"
	if err == nil || err.Error() != want {
		t.Errorf("got %v, want %s", err, want)
	}
	savedNothing(t, refused)
}

func TestReadmeWritesWhatComesThroughAChannelAndEndsWithTheContext(t *testing.T) {
	readings := make(chan float64)
	go func() {
		defer close(readings)
		readings <- 1.5
		readings <- 2
	}()
	path := output(t)
	wrote(t, writeReadings(t.Context(), newWriter(t), path, readings), path, "Readings: 1[1.5] 2[2]")

	// Nothing ever comes, and nobody closes the channel.
	ctx, cancel := context.WithTimeout(t.Context(), 200*time.Millisecond)
	defer cancel()
	late := output(t)
	if err := writeReadings(ctx, newWriter(t), late, make(chan float64)); !errors.Is(err, context.DeadlineExceeded) {
		t.Errorf("got %v, want %v", err, context.DeadlineExceeded)
	}
	savedNothing(t, late)
}

func TestReadmeSplitsOneSourceToTwoSheets(t *testing.T) {
	pages := [][]order{{{"a", true}, {"b", false}, {"c", true}}, {{"d", true}}, {{"e", false}}, nil}
	path := output(t)
	wrote(t, splitOrders(t.Context(), newWriter(t), path, func(_ context.Context, page int) ([]order, error) {
		return pages[page-1], nil
	}), path, "Paid: 1[a] 2[c] 3[d]", "Unpaid: 1[b] 2[e]")

	// Once ctx is done, no other page is asked for.
	ctx, cancel := context.WithCancel(t.Context())
	defer cancel()
	asked, ended := 0, output(t)
	err := splitOrders(ctx, newWriter(t), ended, func(context.Context, int) ([]order, error) {
		asked++
		cancel()
		return pages[0], nil
	})
	if !errors.Is(err, context.Canceled) || asked != 1 {
		t.Errorf("got %v after %d pages", err, asked)
	}
	savedNothing(t, ended)
}

func TestReadmeRunsTheOpsOfAFile(t *testing.T) {
	path := output(t)
	result, err := newWriter(t).Create(t.Context(), path, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		return runOps(session, strings.NewReader(`{"op": "addSheet", "name": "S"}
{"op": "rows", "sheet": "S", "rows": [{"cells": ["a", 1.5]}]}`))
	})
	if err == nil {
		err = failure(result)
	}
	wrote(t, err, path, "S: 1[a 1.5]")
}

func TestReadmeFailureSaysTheErrorOfTheResult(t *testing.T) {
	result, err := newWriter(t).Open(t.Context(), filepath.Join(t.TempDir(), "none.xlsx"), output(t), xlsxgraft.WriteOpenOptions{},
		func(*xlsxgraft.WriteSession) error { return nil })
	if err != nil {
		t.Fatal(err)
	}
	if said := failure(result).Error(); !strings.HasPrefix(said, "xlsx-graft failed\nio: ") {
		t.Errorf("got %q", said)
	}
}

// table is a database whose every query gives rows and then the error end, nil
// for none.
type table struct {
	rows [][]driver.Value
	end  error
	// closed is how often the records of a query were closed.
	closed int
}

func (d *table) open(t *testing.T) *sql.DB {
	db := sql.OpenDB(d)
	t.Cleanup(func() {
		if err := db.Close(); err != nil {
			t.Error(err)
		}
	})
	return db
}

var errNotFaked = errors.New("not faked")

func (d *table) Connect(context.Context) (driver.Conn, error) { return &conn{d}, nil }
func (d *table) Driver() driver.Driver                        { return nil }

type conn struct{ table *table }

func (c *conn) Prepare(string) (driver.Stmt, error) { return nil, errNotFaked }
func (c *conn) Begin() (driver.Tx, error)           { return nil, errNotFaked }
func (c *conn) Close() error                        { return nil }

func (c *conn) QueryContext(context.Context, string, []driver.NamedValue) (driver.Rows, error) {
	return &records{table: c.table}, nil
}

type records struct {
	table *table
	next  int
}

func (r *records) Columns() []string { return []string{"item", "ordered_at", "total"} }

func (r *records) Close() error {
	r.table.closed++
	return nil
}

func (r *records) Next(values []driver.Value) error {
	if r.next == len(r.table.rows) {
		if r.table.end != nil {
			return r.table.end
		}
		return io.EOF
	}
	copy(values, r.table.rows[r.next])
	r.next++
	return nil
}
