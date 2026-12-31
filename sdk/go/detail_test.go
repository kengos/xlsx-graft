package xlsxgraft

import (
	"context"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"testing/quick"
	"time"
	"unicode"
	"unicode/utf8"
)

// The [Diagnostic.Detail] of a diagnostic: the engine's `error.detail`, and
// this package's own for the messages that quote a path, a location, the
// operating system's words or the CLI's stderr.

// own is the diagnostic of this package's own with code, message and detail.
func own(code, message, detail string) Diagnostic {
	return Diagnostic{Code: code, Message: message, Severity: "error", Detail: detail}
}

func TestTheDetailOfTheStatusOfARunIsTheWholeOfStderr(t *testing.T) {
	x := strings.Repeat("x", 200)
	const reason = "the CLI exited with status 1"
	for _, c := range []struct{ stderr, message, detail string }{
		{"", reason, ""},
		{" \n\t\v\f\r ", reason, ""},
		{"oops\n", reason + ": oops", ""},
		{"  oops  \n", reason + ": oops", ""},
		{"\u00a0oops\u00a0\n", reason + ": \u00a0oops\u00a0", ""},
		{x + "\n", reason + ": " + x, ""},
		{x + "y\n", reason + ": " + x + "...", reason + ": " + x + "y"},
		{"a\nb\n", reason + ": a b", reason + ": a\nb"},
		{"\n" + x + "y\x1b\n", reason + ": " + x + "...", reason + ": " + x + "y\x1b"},
		{"a\xff\xfeb", reason + ": a b", reason + ": a\ufffd\ufffdb"},
		{"\xff", reason, reason + ": \ufffd"},
	} {
		got := exitStatus(run{status: 1, stderr: c.stderr})
		if want := own("exit_status", c.message, c.detail); !reflect.DeepEqual(got, want) {
			t.Errorf("exitStatus(%q) = %q / %q, want %q / %q", c.stderr, got.Message, got.Detail, c.message, c.detail)
		}
	}
	got := exitStatus(run{status: -1, signal: 9, stderr: "a\nb"})
	if want := own("exit_status", "the CLI was killed by signal 9: a b", "the CLI was killed by signal 9: a\nb"); !reflect.DeepEqual(got, want) {
		t.Errorf("killed: %+v", got)
	}
}

func TestTheDetailOfAFileThatCannotBeWrittenIsTheWholeError(t *testing.T) {
	x := strings.Repeat("x", 200)
	const before, after = "the workbook could not be written to a temporary file (", ")"
	for _, c := range []struct{ err, shown, whole string }{
		{"gone", "gone", ""},
		{x, x, ""},
		{x + "y", x + "...", x + "y"},
		{"a\nb", "a b", "a\nb"},
		{"a\xffb", "a b", "a\ufffdb"},
	} {
		detail := ""
		if c.whole != "" {
			detail = before + c.whole + after
		}
		got := notWritten("the workbook", errors.New(c.err))
		if want := own("io", before+c.shown+after, detail); !reflect.DeepEqual(got, want) {
			t.Errorf("notWritten(%q) = %q / %q", c.err, got.Message, got.Detail)
		}
	}
}

// long is a path of more than 200 characters in a folder that does not exist,
// ending with name.
func long(t *testing.T, name string) string {
	t.Helper()
	return filepath.Join(t.TempDir(), strings.Repeat("d", 200), name)
}

// cutAndWhole reports a diagnostic with code whose message is not before, the
// first 200 characters of text and then after, or whose detail is not before
// and the whole of text and after.
func cutAndWhole(t *testing.T, d *Diagnostic, code, before, text, after string) {
	t.Helper()
	message, detail := before+string([]rune(text)[:200])+"..."+after, before+text+after
	if d == nil || d.Code != code || d.Message != message || d.Detail != detail {
		t.Errorf("error = %+v\nwant message %q\ndetail %q", d, message, detail)
	}
}

func TestAWorkbookThatCannotBeReadBackHasTheWholeErrorInItsDetail(t *testing.T) {
	path := long(t, "output.xlsx")

	got := readBack(Result[*WriteOutput]{Success: true, Value: &WriteOutput{}}, path)

	cutAndWhole(t, got.Error, "io", "the workbook could not be read from the temporary file the CLI wrote it to (",
		"open "+path+": no such file or directory", ")")
}

func TestATemporaryFolderThatIsNotThereIsWholeInTheDetail(t *testing.T) {
	engineCLI(t)
	t.Setenv("TMPDIR", long(t, "none"))

	got, err := OpenBytes(context.Background(), []byte("x"), func(*Book) (int, error) { return 0, nil })

	const before = "the workbook could not be written to a temporary file ("
	if err != nil || got.Error == nil || !strings.HasSuffix(got.Error.Message, "...)") ||
		!strings.HasPrefix(got.Error.Detail, before+"open "+os.TempDir()+"/xlsx-graft-") ||
		!strings.HasSuffix(got.Error.Detail, ".xlsx: no such file or directory)") {
		t.Errorf("result = %+v, %v", got.Error, err)
	}
}

// The CLI's `sheets` and `read` say on stderr why a file cannot be opened.
func TestAFileThatWillNotOpenHasTheReasonInTheDetail(t *testing.T) {
	engineCLI(t)
	const before = "the CLI exited with status 1: xlsx-graft: failed to open "
	const reason = ": No such file or directory (os error 2)"
	for name, path := range map[string]string{"long": long(t, "book.xlsx"), "a line feed": long(t, "a\nb.xlsx")} {
		for call, read := range map[string]func(*Book) (int, error){
			"sheets": func(b *Book) (int, error) { _, err := b.Sheets(); return 0, err },
			"read":   func(b *Book) (int, error) { _, err := everyRow(b.SheetAt(0).Rows()); return 0, err },
		} {
			got, err := Open(context.Background(), path, read)

			whole := before + path + reason
			message := string([]rune(strings.ReplaceAll(whole, "\n", " "))[:len("the CLI exited with status 1: ")+200]) + "..."
			if err != nil || got.Error == nil || got.Error.Code != "exit_status" || got.Error.Message != message || got.Error.Detail != whole {
				t.Errorf("%s, %s: error = %+v, %v\nwant %q\n%q", name, call, got.Error, err, message, whole)
			}
		}
	}
}

// The engine's `error.detail`, from each command that prints a result.
func TestTheDetailOfTheEnginesErrorIsTheDiagnostics(t *testing.T) {
	ctx := context.Background()
	verifier, err := NewVerifier(nil, WithCLI(engineCLI(t)))
	if err != nil {
		t.Fatal(err)
	}
	viewer, err := NewViewer()
	if err != nil {
		t.Fatal(err)
	}
	writer := engineWriter(t, nil)
	const reason = ": No such file or directory (os error 2)"
	for name, call := range map[string]func(path string) (*Diagnostic, error){
		"verify": func(path string) (*Diagnostic, error) {
			r, err := verifier.Verify(ctx, path, VerifyRules{})
			return r.Error, err
		},
		"tree": func(path string) (*Diagnostic, error) {
			r, err := viewer.Tree(ctx, path)
			return r.Error, err
		},
		"describe-sheet": func(path string) (*Diagnostic, error) {
			r, err := viewer.DescribeSheet(ctx, path, SheetRequest{})
			return r.Error, err
		},
		"write": func(path string) (*Diagnostic, error) {
			r, err := writer.Open(ctx, path, filepath.Join(t.TempDir(), "out.xlsx"), WriteOpenOptions{}, func(*WriteSession) error { return nil })
			return r.Error, err
		},
	} {
		path := long(t, "a\nb.xlsx")
		got, err := call(path)
		if err != nil || got == nil || got.Code != "io" || got.Detail != path+" could not be opened"+reason ||
			!strings.HasSuffix(got.Message, "… could not be opened"+reason) {
			t.Errorf("%s: error = %+v, %v", name, got, err)
		}
		got, err = call("missing.xlsx")
		if err != nil || got == nil || got.Message != "missing.xlsx could not be opened"+reason || got.Detail != "" {
			t.Errorf("%s, short: error = %+v, %v", name, got, err)
		}
	}
}

// A sheet name the caller gave is whole in the detail of `read`'s end line.
func TestARefusedSheetNameIsWholeInTheDetail(t *testing.T) {
	engineCLI(t)
	path := writeWorkbook(t, worksheet("Data", ""))
	name := strings.Repeat("n", 201)

	got, err := Open(context.Background(), path, func(b *Book) ([]Row, error) { return everyRow(b.Sheet(name).Rows()) })

	// The engine marks a cut with `…`, this package with `...`.
	want := own("sheet_not_found", `no sheet is named "`+name[:200]+`…"`, `no sheet is named "`+name+`"`)
	if got.Error == nil || !reflect.DeepEqual(*got.Error, want) {
		t.Errorf("error = %+v", got.Error)
	}
	if err != nil {
		t.Error(err)
	}
}

func TestAnErrorOfTheEngineWithNoDetailKeyIsOutOfTheContract(t *testing.T) {
	for name, detail := range map[string]string{"no key": "", "a number": `,"detail":1`} {
		body := `{"ok":false,"sheet":null,"rows":0,"error":{"code":"io","message":"m"` + detail + `},"diagnostics":[]}`

		got, _ := readFake(t, lines(body)+"exit 0")

		if want := refused[any](invalidOutput("the end line last", body)); !reflect.DeepEqual(got, want) {
			t.Errorf("%s: result = %+v", name, got.Error)
		}
	}
}

// A location is the caller's: its name is quoted, and whole in the detail, which
// keeps the row of the sheet.
func TestTheNameOfALocationIsQuotedAndWholeInTheDetail(t *testing.T) {
	engineCLI(t)
	data, err := os.ReadFile("/usr/share/zoneinfo/America/New_York")
	if err != nil {
		t.Fatal(err)
	}
	path := writeWorkbook(t, worksheet("Skipped", `<row r="2"><c t="d"><v>2024-03-10T02:30:00</v></c></row>`))
	const before, after = "row 2: 2024-03-10 02:30:00.000 cannot be placed in ", ": its daylight saving skips it"
	x := strings.Repeat("z", 200)
	for _, c := range []struct{ name, shown, detail string }{
		{x, x, ""},
		{x + "y", x + "...", before + x + "y" + after},
		{"a\nb", "a b", before + "a\nb" + after},
		{"a\xffb", "a b", before + "a\ufffdb" + after},
	} {
		loc, err := time.LoadLocationFromTZData(c.name, data)
		if err != nil {
			t.Fatal(err)
		}

		got, err := Open(context.Background(), path, func(b *Book) ([]Row, error) {
			return everyRow(b.SheetAt(0).Rows())
		}, WithLocation(loc))

		if want := own("datetime_unrepresentable", before+c.shown+after, c.detail); err != nil || got.Error == nil || !reflect.DeepEqual(*got.Error, want) {
			t.Errorf("%q: error = %+v, %v", c.name, got.Error, err)
		}
	}
}

// What the CLI printed may hold the workbook's words: it has no detail.
func TestTheTypeOfAValueIsQuotedWithNoDetail(t *testing.T) {
	x := strings.Repeat("k", 200)
	for kind, shown := range map[string]string{x + "y": x + "...", `a\nb`: "a b"} {
		got, _ := readFake(t, lines(`{"row":4,"cells":[{"type":"`+kind+`","value":1}]}`, endLine)+"exit 0")

		want := own("unknown_value", "row 4: the CLI returned a value of type "+shown+", which this package does not know", "")
		if !reflect.DeepEqual(got, refused[any](want)) {
			t.Errorf("result = %+v", got.Error)
		}
	}
	if got := invalidOutput("x", "a\n"+x); got.Detail != "" {
		t.Errorf("invalidOutput: detail %q", got.Detail)
	}
}

func TestADetailIsThereOnlyWhenTheMessageSaysLess(t *testing.T) {
	pieces := []string{"a", " ", "é", "表", "😀", "\n", "\u202e", "\x00", "\xff"}
	say := func(text string) string { return "<" + text + ">" }
	property := func(picks []byte, repeat uint8) bool {
		var built strings.Builder
		for _, pick := range picks {
			built.WriteString(pieces[int(pick)%len(pieces)])
		}
		text := strings.Repeat(built.String(), int(repeat)%20)
		d := problemQuoting("c", text, say)
		entire := say(string([]rune(text)))
		return strings.IndexFunc(d.Message, func(r rune) bool { return !unicode.IsGraphic(r) }) < 0 &&
			utf8.ValidString(d.Message) && utf8.ValidString(d.Detail) &&
			(d.Detail == "" && d.Message == entire || d.Detail == entire && d.Message != entire)
	}
	if err := quick.Check(property, &quick.Config{MaxCount: 2000}); err != nil {
		t.Error(err)
	}
}
