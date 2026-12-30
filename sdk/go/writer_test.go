package xlsxgraft

import (
	"archive/zip"
	"bytes"
	"context"
	"errors"
	"fmt"
	"io"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"regexp"
	"strings"
	"testing"
	"time"
)

// A Writer against the real CLI (docs/sdk.md § Writing in an SDK): the
// workbook each entry writes, and the whole Result of a session that is
// saved, stopped or refused.

// engineWriter is a Writer for policy that runs the engine's CLI.
func engineWriter(t *testing.T, policy map[string]any) *Writer {
	t.Helper()
	writer, err := NewWriter(policy, WithCLI(engineCLI(t)))
	if err != nil {
		t.Fatal(err)
	}
	return writer
}

// session is a call of one of a Writer's four methods, its context and its
// books bound.
type session func(build func(*WriteSession) error) (Result[*WriteOutput], error)

// written is the result of a session that must return no error.
func written(t *testing.T, run session, build func(*WriteSession) error) Result[*WriteOutput] {
	t.Helper()
	result, err := run(build)
	if err != nil {
		t.Fatalf("error %v, result %+v", err, result)
	}
	return result
}

func createTo(writer *Writer, output string, options WriteCreateOptions) session {
	return func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
		return writer.Create(context.Background(), output, options, build)
	}
}

func createBytes(writer *Writer, options WriteCreateOptions) session {
	return func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
		return writer.CreateBytes(context.Background(), options, build)
	}
}

func addSheet(name string) map[string]any {
	return map[string]any{"op": "addSheet", "name": name}
}

// rowsOp is a `rows` op that writes one row of cells to sheet.
func rowsOp(sheet string, cells ...any) map[string]any {
	return map[string]any{"op": "rows", "sheet": sheet, "rows": []any{map[string]any{"cells": cells}}}
}

// ops is a build that writes each of ops, and returns the first error.
func ops(ops ...map[string]any) func(*WriteSession) error {
	return func(session *WriteSession) error {
		for _, op := range ops {
			if err := session.RawOp(op); err != nil {
				return err
			}
		}
		return nil
	}
}

// sheet1 writes the sheet `Sheet1` with the row "a", 1.
var sheet1 = ops(addSheet("Sheet1"), rowsOp("Sheet1", "a", 1))

// notCalled is a build that must not be called.
func notCalled(t *testing.T) func(*WriteSession) error {
	return func(*WriteSession) error {
		t.Error("build was called")
		return nil
	}
}

// same reports a got that is not want, whole.
func same(t *testing.T, got, want any) {
	t.Helper()
	if !reflect.DeepEqual(got, want) {
		t.Errorf("got  %s\nwant %s", shown(got), shown(want))
	}
}

// shown is value with what its pointers point to.
func shown(value any) string {
	if r, ok := value.(Result[*WriteOutput]); ok {
		text := fmt.Sprintf("Success %v, Error %+v, Diagnostics %#v", r.Success, r.Error, r.Diagnostics)
		if r.Value != nil {
			text += fmt.Sprintf(", Value %+v, StylesPart %+v, Stop %+v", *r.Value, r.Value.StylesPart, r.Value.Stop)
		}
		return text
	}
	return fmt.Sprintf("%#v", value)
}

// saved is the result of a session that wrote sheets.
func saved(workbook []byte, sheets ...WriteOutputSheet) Result[*WriteOutput] {
	return Result[*WriteOutput]{Success: true, Value: &WriteOutput{Workbook: workbook, Sheets: sheets, StylesPart: &WriteOutputStylesPart{CellFormats: 1}}}
}

// stoppedBy is the result of a session the engine ended for diagnostic, at
// stop.
func stoppedBy(stop *WriteOutputStop, diagnostics ...Diagnostic) Result[*WriteOutput] {
	return Result[*WriteOutput]{Value: &WriteOutput{Stop: stop}, Diagnostics: diagnostics}
}

// noName is the diagnostic of an `addSheet` op without `name` at line.
func noName(line int) Diagnostic {
	return Diagnostic{
		Code:     "op_invalid",
		Message:  "the op has no `name`",
		Severity: "error",
		Args:     map[string]any{"reason": "required", "op": "addSheet", "hint": "name"},
		Location: map[string]any{"line": float64(line), "pointer": ""},
	}
}

// badOp is an op the engine refuses.
var badOp = map[string]any{"op": "addSheet"}

// contents are the values of the rows of each sheet of the workbook at path,
// as `name: [values] ...`.
func contents(t *testing.T, path string) []string {
	t.Helper()
	result, err := Open(context.Background(), path, func(book *Book) ([]string, error) {
		sheets, err := book.Sheets()
		var all []string
		for _, sheet := range sheets {
			text := sheet.Name + ":"
			rows := book.SheetAt(sheet.Index).Rows()
			for rows.Next() {
				text += fmt.Sprintf(" %d%v", rows.Row().Number, rows.Row().Values)
			}
			err = errors.Join(err, rows.Err())
			all = append(all, text)
		}
		return all, err
	}, WithCLI(engineCLI(t)))
	if err != nil || !result.Success {
		t.Fatalf("reading %s: %+v, %v", path, result, err)
	}
	return result.Value
}

// contentsOf is as contents, of a workbook in memory.
func contentsOf(t *testing.T, workbook []byte) []string {
	t.Helper()
	path := filepath.Join(t.TempDir(), "bytes.xlsx")
	if err := os.WriteFile(path, workbook, 0o600); err != nil {
		t.Fatal(err)
	}
	return contents(t, path)
}

// entries are the names of the files in dir.
func entries(t *testing.T, dir string) []string {
	t.Helper()
	files, err := os.ReadDir(dir)
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for _, file := range files {
		names = append(names, file.Name())
	}
	return names
}

var newSheet1 = WriteOutputSheet{Name: "Sheet1", Added: true, FirstRow: ptr(1), LastRow: ptr(1)}

func TestCreateWritesAWorkbookToTheOutput(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), sheet1)

	same(t, result, saved(nil, newSheet1))
	same(t, contents(t, path), []string{"Sheet1: 1[a 1]"})
}

func TestCreateBytesReturnsTheWorkbook(t *testing.T) {
	tmp := t.TempDir()
	t.Setenv("TMPDIR", tmp)

	result := written(t, createBytes(engineWriter(t, map[string]any{"maxEntries": 1000}), WriteCreateOptions{}), sheet1)

	if result.Value == nil || !bytes.HasPrefix(result.Value.Workbook, []byte("PK")) {
		t.Fatalf("result = %s", shown(result))
	}
	same(t, result, saved(result.Value.Workbook, newSheet1))
	same(t, entries(t, tmp), []string(nil))
	same(t, contentsOf(t, result.Value.Workbook), []string{"Sheet1: 1[a 1]"})
}

func TestOpenKeepsTheSheetsOfTheInputAndMayWriteOverIt(t *testing.T) {
	path := filepath.Join(t.TempDir(), "book.xlsx")
	writer := engineWriter(t, nil)
	written(t, createTo(writer, path, WriteCreateOptions{}), sheet1)

	result, err := writer.Open(context.Background(), path, path, WriteOpenOptions{}, ops(addSheet("Second")))
	if err != nil {
		t.Fatal(err)
	}

	same(t, result, saved(nil, WriteOutputSheet{Name: "Sheet1"}, WriteOutputSheet{Name: "Second", Added: true}))
	same(t, contents(t, path), []string{"Sheet1: 1[a 1]", "Second:"})
}

func TestOpenBytesTakesAndReturnsBytes(t *testing.T) {
	tmp := t.TempDir()
	t.Setenv("TMPDIR", tmp)
	data, err := os.ReadFile("../../fixtures/pivot.xlsx")
	if err != nil {
		t.Fatal(err)
	}

	result, err := engineWriter(t, nil).OpenBytes(context.Background(), data, WriteOpenOptions{}, ops(
		map[string]any{"op": "appendRows", "sheet": "Data", "rows": []any{map[string]any{"cells": []any{"a", 1}}, map[string]any{"cells": []any{"b", 2}}}},
		addSheet("New"),
	))
	if err != nil || result.Value == nil {
		t.Fatalf("result %s, error %v", shown(result), err)
	}

	want := saved(result.Value.Workbook,
		WriteOutputSheet{Name: "Pivot"},
		WriteOutputSheet{Name: "Data", FirstRow: ptr(6), LastRow: ptr(7), RowsOp: ptr("appendRows")},
		WriteOutputSheet{Name: "New", Added: true},
	)
	want.Value.StylesPart.CellFormats = 5
	same(t, result, want)
	same(t, entries(t, tmp), []string(nil))
	if got := contentsOf(t, result.Value.Workbook); len(got) != 3 || !strings.HasSuffix(got[1], " 6[a 1] 7[b 2]") {
		t.Errorf("contents = %q", got)
	}
}

func TestAnOpTheEngineDoesNotTakeStopsTheSessionAndNothingIsSaved(t *testing.T) {
	writer := engineWriter(t, nil)
	path := filepath.Join(t.TempDir(), "out.xlsx")
	stopped := 0

	for range 300 {
		result := written(t, createTo(writer, path, WriteCreateOptions{}), func(session *WriteSession) error {
			if err := session.RawOp(badOp); err != nil {
				t.Errorf("RawOp = %v", err)
			}
			if session.Stopped() {
				stopped++
			}
			return nil
		})
		same(t, result, stoppedBy(&WriteOutputStop{Call: 0}, noName(2)))
	}

	same(t, stopped, 300)
	same(t, entries(t, filepath.Dir(path)), []string(nil))
}

func TestStoppedIsFalseWhileTheEngineTakesTheOps(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), func(session *WriteSession) error {
		for i := range 100 {
			if session.Stopped() {
				t.Errorf("stopped before op %d", i)
			}
			if err := session.RawOp(addSheet(fmt.Sprintf("S%d", i))); err != nil {
				return err
			}
		}
		for range 2 {
			if session.Stopped() {
				t.Error("stopped after the last op")
			}
		}
		return nil
	})

	if !result.Success || len(result.Value.Sheets) != 100 {
		t.Errorf("result = %s", shown(result))
	}
}

func TestTheStopIsTheCallThatWroteTheOpHoweverTheOpsWereSent(t *testing.T) {
	many := func(n int) []map[string]any {
		var list []map[string]any
		for i := range n {
			list = append(list, addSheet(fmt.Sprintf("S%d", i)))
		}
		return append(list, badOp)
	}
	for name, tc := range map[string]struct {
		build func(*WriteSession) error
		call  int
		line  int
	}{
		"in the first send": {ops(addSheet("A"), badOp, addSheet("B")), 1, 3},
		// The first send is followed by two blank lines.
		"after a send": {func(session *WriteSession) error {
			if err := session.RawOp(addSheet("A")); err != nil || session.Stopped() {
				t.Errorf("error %v, or stopped", err)
			}
			return ops(badOp, addSheet("B"))(session)
		}, 1, 5},
		"after the ops of 64 KiB, sent by themselves": {ops(many(3000)...), 3000, 3004},
		"with more ops than a pipe holds after it": {func(session *WriteSession) error {
			if err := session.RawOp(badOp); err != nil {
				return err
			}
			return ops(many(20000)...)(session)
		}, 0, 2},
	} {
		result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), tc.build)
		t.Run(name, func(t *testing.T) { same(t, result, stoppedBy(&WriteOutputStop{Call: tc.call}, noName(tc.line))) })
	}
}

func TestTheStopCountsTheBlankLinesOfEachPolicy(t *testing.T) {
	for limit, line := range map[int]int{
		// 72 KiB and 2 bytes are 730 lines of 100 spaces and a line feed.
		100: 733,
		// A blank line is 64 KiB at most, whatever the engine takes.
		100_000: 5,
	} {
		result := written(t, createBytes(engineWriter(t, map[string]any{"maxOpsLineBytes": limit}), WriteCreateOptions{}), func(session *WriteSession) error {
			err := session.RawOp(addSheet("A"))
			if session.Stopped() {
				t.Error("stopped")
			}
			return errors.Join(err, session.RawOp(badOp))
		})
		same(t, result, stoppedBy(&WriteOutputStop{Call: 1}, noName(line)))
	}
}

func TestTheStopIsAtTheFirstErrorAndNotAtAWarningBeforeIt(t *testing.T) {
	at := func(severity string, line int) string {
		return fmt.Sprintf(`{"code":"c","message":"m","severity":"%s","args":{},"location":{"line":%d},"decidedBy":null,"fix":null}`, severity, line)
	}
	// It reads no op, so the session stops at the send of all three lines.
	writer := fakeWriter(t, nil, "exec <&-; "+lines(`{"ok":false,"error":null,"diagnostics":[`+at("warn", 2)+","+at("error", 3)+","+at("error", 2)+`],`+wroteNothing)+"; exit 1")

	result := written(t, createBytes(writer, WriteCreateOptions{}), ops(addSheet("A"), addSheet("B")))

	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 1}})
}

func TestThereIsNoStopWhenTheFirstErrorHasNoLineThoughALaterOneHas(t *testing.T) {
	at := func(location string) string {
		return `{"code":"c","message":"m","severity":"error","args":{},"location":` + location + `,"decidedBy":null,"fix":null}`
	}
	writer := fakeWriter(t, nil, "exec <&-; "+lines(`{"ok":false,"error":null,"diagnostics":[`+at("{}")+","+at(`{"line":3}`)+`],`+wroteNothing)+"; exit 1")

	result := written(t, createBytes(writer, WriteCreateOptions{}), ops(addSheet("A"), addSheet("B")))

	same(t, result.Value, &WriteOutput{})
	same(t, len(result.Diagnostics), 2)
}

func TestThereIsNoStopForAFaultThatIsAtNoCall(t *testing.T) {
	long := func(limit, line int) Diagnostic {
		return Diagnostic{
			Code: "op_invalid", Severity: "error",
			Message:  fmt.Sprintf("the line is longer than the %d bytes an op may take", limit),
			Args:     map[string]any{"reason": "too_large", "op": "", "hint": fmt.Sprint(limit)},
			Location: map[string]any{"line": float64(line)},
		}
	}
	date := time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)

	first := written(t, createBytes(engineWriter(t, map[string]any{"maxOpsLineBytes": 1}), WriteCreateOptions{}), ops(addSheet("A")))
	save := written(t, createBytes(engineWriter(t, map[string]any{"maxOpsLineBytes": 40}), WriteCreateOptions{Created: date, Modified: date}), ops(addSheet("Sheet1")))
	call := written(t, createBytes(engineWriter(t, map[string]any{"maxOpsLineBytes": 16}), WriteCreateOptions{}), ops(addSheet("Sheet1")))

	same(t, first, stoppedBy(nil, long(1, 1)))
	// 72 KiB and 2 bytes of blank lines of 40 spaces and a line feed, after
	// two ops: 1,798 whole and a last one of 12 bytes.
	same(t, save, stoppedBy(nil, long(40, 1802)))
	same(t, call, stoppedBy(&WriteOutputStop{Call: 0}, long(16, 2)))
}

func TestAPolicyWithAShortLineStillTellsAStopAtOnce(t *testing.T) {
	writer := engineWriter(t, map[string]any{"maxOpsLineBytes": 100})
	stopped := 0
	for range 20 {
		written(t, createBytes(writer, WriteCreateOptions{}), func(session *WriteSession) error {
			err := session.RawOp(badOp)
			if session.Stopped() {
				stopped++
			}
			return err
		})
	}
	result := written(t, createBytes(writer, WriteCreateOptions{}), func(session *WriteSession) error {
		if session.Stopped() {
			t.Error("stopped by the blank lines")
		}
		return sheet1(session)
	})

	if stopped != 20 || !result.Success {
		t.Errorf("stopped %d of 20, result %s", stopped, shown(result))
	}
}

func TestAnInputThatCannotBeReadIsAnIoErrorAndBuildIsCalled(t *testing.T) {
	dir := t.TempDir()
	missing := filepath.Join(dir, "none.xlsx")
	called := false

	result, err := engineWriter(t, nil).Open(context.Background(), missing, filepath.Join(dir, "out.xlsx"), WriteOpenOptions{}, func(session *WriteSession) error {
		called = true
		return session.RawOp(addSheet("New"))
	})

	same(t, result, Result[*WriteOutput]{Value: &WriteOutput{}, Error: ptr(problem("io", missing+" could not be opened: No such file or directory (os error 2)"))})
	if err != nil || !called {
		t.Errorf("error %v, build called %v", err, called)
	}
}

func TestAnOutputWhoseFolderIsMissingIsAnIoErrorOfTheEngine(t *testing.T) {
	result := written(t, createTo(engineWriter(t, nil), filepath.Join(t.TempDir(), "none", "out.xlsx"), WriteCreateOptions{}), sheet1)

	if result.Success || result.Error == nil || result.Error.Code != "io" {
		t.Errorf("result = %s", shown(result))
	}
	same(t, result.Value, &WriteOutput{})
}

func TestAPathThatIsEmptyOrHoldsANULIsInvalidArgAndBuildIsNotCalled(t *testing.T) {
	writer := engineWriter(t, nil)
	ctx, build := context.Background(), notCalled(t)
	for path, message := range map[string]string{"": "a path must not be empty", "a\x00b": "a path must not hold a NUL"} {
		want := Result[*WriteOutput]{Error: ptr(problem("invalid_arg", message))}

		created, createErr := writer.Create(ctx, path, WriteCreateOptions{}, build)
		from, fromErr := writer.Open(ctx, path, "out.xlsx", WriteOpenOptions{}, build)
		to, toErr := writer.Open(ctx, "in.xlsx", path, WriteOpenOptions{}, build)

		same(t, []Result[*WriteOutput]{created, from, to}, []Result[*WriteOutput]{want, want, want})
		if err := errors.Join(createErr, fromErr, toErr); err != nil {
			t.Errorf("%q: %v", path, err)
		}
	}
}

func TestAPolicyTheEngineDoesNotTakeStopsTheSessionAtItsFirstSend(t *testing.T) {
	stopped := false
	result := written(t, createBytes(engineWriter(t, map[string]any{"maxEntries": "x"}), WriteCreateOptions{}), func(session *WriteSession) error {
		stopped = session.Stopped()
		return nil
	})

	same(t, result, stoppedBy(nil, Diagnostic{
		Code: "policy_invalid", Severity: "error", Message: "the policy `maxEntries` is not a positive integer",
		Args:     map[string]any{"key": "maxEntries", "reason": "wrong_type", "hint": "a positive integer"},
		Location: map[string]any{},
	}))
	same(t, stopped, true)
}

func TestTheOptionsAreSentToTheEngine(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")
	writer := engineWriter(t, nil)
	tokyo := time.FixedZone("", 9*60*60)

	written(t, createTo(writer, path, WriteCreateOptions{
		Default:  map[string]any{"font": map[string]any{"name": "Courier New", "size": 9.5}, "rowHeight": 20},
		Created:  time.Date(2024, 1, 31, 8, 30, 0, 999_999_999, tokyo),
		Modified: time.Date(2024, 2, 1, 0, 0, 0, 0, time.UTC),
	}), sheet1)

	created := entry(t, path, "docProps/core.xml")
	if !regexp.MustCompile(`<dcterms:created[^>]*>2024-01-30T23:30:00Z<`).MatchString(created) ||
		!regexp.MustCompile(`<dcterms:modified[^>]*>2024-02-01T00:00:00Z<`).MatchString(created) {
		t.Errorf("core.xml = %s", created)
	}
	if styles := entry(t, path, "xl/styles.xml"); !strings.Contains(styles, `"Courier New"`) || !strings.Contains(styles, `"9.5"`) {
		t.Errorf("styles.xml = %s", styles)
	}

	if _, err := writer.Open(context.Background(), path, path, WriteOpenOptions{Modified: time.Date(2025, 6, 7, 8, 9, 10, 0, time.UTC)}, ops()); err != nil {
		t.Fatal(err)
	}
	opened := entry(t, path, "docProps/core.xml")
	if !strings.Contains(opened, ">2024-01-30T23:30:00Z<") || !strings.Contains(opened, ">2025-06-07T08:09:10Z<") {
		t.Errorf("core.xml = %s", opened)
	}
}

// entry is the text of the zip entry name of the workbook at path.
func entry(t *testing.T, path, name string) string {
	t.Helper()
	archive, err := zip.OpenReader(path)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = archive.Close() }()
	file, err := archive.Open(name)
	if err != nil {
		t.Fatal(err)
	}
	text, err := io.ReadAll(file)
	if err != nil {
		t.Fatal(err)
	}
	return string(text)
}

func TestAFaultOfADefaultOrOfARuleIsADiagnosticAtLine1(t *testing.T) {
	writer := engineWriter(t, nil)

	height := written(t, createBytes(writer, WriteCreateOptions{Default: map[string]any{"rowHeight": -1}}), sheet1)
	rule := written(t, createBytes(writer, WriteCreateOptions{Rules: VerifyRules{FailOn: "nope"}}), sheet1)

	same(t, height, stoppedBy(nil, Diagnostic{
		Code: "op_invalid", Severity: "error", Message: "the op has a value that is out of range; it must be 0 to 409",
		Args:     map[string]any{"reason": "out_of_range", "op": "create", "hint": "0 to 409"},
		Location: map[string]any{"line": 1.0, "pointer": "/default/rowHeight"},
	}))
	same(t, rule, stoppedBy(nil, Diagnostic{
		Code: "rules_invalid", Severity: "error", Message: "the rules `failOn` is not a value it takes; it takes error, warn",
		Args:      map[string]any{"key": "failOn", "reason": "unknown_value", "hint": "error, warn"},
		Location:  map[string]any{"line": 1.0, "pointer": "/rules"},
		DecidedBy: map[string]any{"kind": "template"},
	}))
}

func TestAWorkbookThatFailsItsVerificationIsNotSaved(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")
	if err := os.WriteFile(path, []byte("before"), 0o600); err != nil {
		t.Fatal(err)
	}

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{Rules: VerifyRules{Targets: []string{"excel 2016"}}}), func(session *WriteSession) error {
		err := ops(addSheet("Sheet1"), map[string]any{"op": "cell", "sheet": "Sheet1", "at": "A1", "formula": "SEQUENCE(3)"})(session)
		if session.Stopped() {
			t.Error("stopped")
		}
		return err
	})

	var codes []string
	for _, d := range result.Diagnostics {
		codes = append(codes, d.Severity+" "+d.Code)
	}
	same(t, codes, []string{"error target_function_unsupported", "error target_feature_unsupported"})
	result.Diagnostics = nil
	same(t, result, stoppedBy(nil))
	kept, _ := os.ReadFile(path)
	same(t, string(kept), "before")
}

func TestTheProblemsTheInputHadAreCarried(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsm")

	result, err := engineWriter(t, nil).Open(context.Background(), macro, path, WriteOpenOptions{}, ops())
	if err != nil {
		t.Fatal(err)
	}

	denied := func(part string) Diagnostic {
		return Diagnostic{
			Code: "part_denied", Severity: "error",
			Message:   "the part, or a relationship it declares, holds macro content, which is denied unless the template allows it",
			Args:      map[string]any{"kind": "macro"},
			Location:  map[string]any{"part": part},
			DecidedBy: map[string]any{"kind": "default"},
			Fix:       map[string]any{"in": "template", "list": "parts.allow", "add": "macro"},
		}
	}
	want := saved(nil, WriteOutputSheet{Name: "Sheet1"})
	want.Value.CarriedDiagnostics = []Diagnostic{denied("/xl/workbook.xml"), denied("/xl/vbaProject.bin")}
	same(t, result, want)
}

func TestAMistakeInTheOptionsIsAnErrorAndNeitherTheCLINorBuildRuns(t *testing.T) {
	marker := filepath.Join(t.TempDir(), "run")
	t.Setenv(envVar, "")
	writer, err := NewWriter(nil, WithCLI(fake(t, "touch '"+marker+"'")))
	if err != nil {
		t.Fatal(err)
	}
	after := time.Date(9999, 12, 31, 23, 0, 0, 0, time.FixedZone("", -5*60*60))
	before := time.Date(0, 6, 1, 0, 0, 0, 0, time.UTC)
	ctx, build := context.Background(), notCalled(t)

	for message, options := range map[string]WriteCreateOptions{
		"xlsxgraft: Default: font.sizes[1]: NaN is not a number JSON has": {Default: map[string]any{"font": map[string]any{"sizes": []any{1, math.NaN()}}}},
		"xlsxgraft: Created: the year 10000 in UTC is not from 1 to 9999": {Created: after},
		"xlsxgraft: Modified: the year 0 in UTC is not from 1 to 9999":    {Modified: before},
		"xlsxgraft: Rules: Targets[1] is not UTF-8":                       {Rules: VerifyRules{Targets: []string{"excel", "\xff"}}},
		"xlsxgraft: Rules: BestEffort[0] is not UTF-8":                    {Rules: VerifyRules{BestEffort: []string{"\xff"}}},
		"xlsxgraft: Rules: AllowFunctions[0] is not UTF-8":                {Rules: VerifyRules{AllowFunctions: []string{"\xff"}}},
		"xlsxgraft: Rules: AllowParts[0] is not UTF-8":                    {Rules: VerifyRules{AllowParts: []string{"\xff"}}},
		"xlsxgraft: Rules: FailOn is not UTF-8":                           {Rules: VerifyRules{FailOn: "\xff"}},
	} {
		// The paths are wrong too: the options are looked at first.
		results, errs := make([]Result[*WriteOutput], 4), make([]error, 4)
		results[0], errs[0] = writer.Create(ctx, "", options, build)
		results[1], errs[1] = writer.CreateBytes(ctx, options, build)
		opens := 2
		if options.Default == nil && options.Created.IsZero() {
			opens = 4
			open := WriteOpenOptions{Modified: options.Modified, Rules: options.Rules}
			results[2], errs[2] = writer.Open(ctx, "", "", open, build)
			results[3], errs[3] = writer.OpenBytes(ctx, nil, open, build)
		}
		for i := range opens {
			same(t, results[i], Result[*WriteOutput]{})
			if errs[i] == nil || errs[i].Error() != message {
				t.Errorf("entry %d: error = %v, want %s", i, errs[i], message)
			}
		}
	}
	if _, err := os.Stat(marker); !errors.Is(err, os.ErrNotExist) {
		t.Errorf("the CLI was run (%v)", err)
	}
}

func TestDatesAtTheEndsOfTheRangeAreTaken(t *testing.T) {
	// A second after the zero time, which is not sent.
	first := time.Date(1, 1, 1, 0, 0, 1, 0, time.UTC)
	last := time.Date(9999, 12, 31, 23, 59, 59, 0, time.UTC)

	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{Created: first, Modified: last}), sheet1)

	if !result.Success {
		t.Errorf("result = %s", shown(result))
	}
}

func TestNewWriterFailsAsNewVerifierDoes(t *testing.T) {
	t.Setenv(envVar, "")
	none, unwritable := NewWriter(map[string]any{"maxEntries": math.NaN()}, WithCLI("xlsx-graft"))
	if none != nil || unwritable == nil || !strings.HasPrefix(unwritable.Error(), "xlsxgraft: the policy cannot be written as JSON: ") {
		t.Errorf("writer %v, error %v", none, unwritable)
	}
	t.Setenv("PATH", t.TempDir())
	none, err := NewWriter(nil)
	var notFound *CLINotFoundError
	if none != nil || !errors.As(err, &notFound) {
		t.Errorf("writer %v, error %v", none, err)
	}
}
