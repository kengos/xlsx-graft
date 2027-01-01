package xlsxgraft

import (
	"context"
	"errors"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
	"sync"
	"testing"
	"time"
)

// How a call of a Writer ends when the workbook is not saved: what build
// returned, a panic, an op that is no JSON, ctx done, and a CLI that cannot
// start or gives no result (docs/sdk.md § Writing in an SDK). No file, no
// temporary folder and no process is left.

const wroteNothing = `"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}`

// savedNothing is what a fake CLI prints for a session it says it saved.
const savedNothing = `{"ok":true,"error":null,"diagnostics":[],` + wroteNothing

// fakeWriter is a Writer for policy whose CLI runs body.
func fakeWriter(t *testing.T, policy map[string]any, body string) *Writer {
	t.Helper()
	t.Setenv(envVar, "")
	writer, err := NewWriter(policy, WithCLI(fake(t, "[ \"$1\" = write ] || exit 99\n"+body)))
	if err != nil {
		t.Fatal(err)
	}
	return writer
}

// outcome is what a session returned, or how it was left.
type outcome struct {
	result   Result[*WriteOutput]
	err      error
	panicked any
	// returned is whether the method returned.
	returned bool
}

// ending runs run with build on a goroutine of its own, which build may leave.
func ending(run session, build func(*WriteSession) error) outcome {
	var got outcome
	done := make(chan struct{})
	go func() {
		defer close(done)
		defer func() { got.panicked = recover() }()
		got.result, got.err = run(build)
		got.returned = true
	}()
	<-done
	return got
}

// books are the four entries of writer on files of dir: `in.xlsx`, a workbook
// with the sheet `Sheet1`, and `out.xlsx`, which holds "before".
func books(ctx context.Context, t *testing.T, writer *Writer, dir string) map[string]session {
	t.Helper()
	input, output := filepath.Join(dir, "in.xlsx"), filepath.Join(dir, "out.xlsx")
	made := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), sheet1)
	if err := errors.Join(os.WriteFile(input, made.Value.Workbook, 0o600), os.WriteFile(output, []byte("before"), 0o600)); err != nil {
		t.Fatal(err)
	}
	return map[string]session{
		"Create": func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
			return writer.Create(ctx, output, WriteCreateOptions{}, build)
		},
		"CreateBytes": func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
			return writer.CreateBytes(ctx, WriteCreateOptions{}, build)
		},
		"Open": func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
			return writer.Open(ctx, input, output, WriteOpenOptions{}, build)
		},
		"OpenBytes": func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
			return writer.OpenBytes(ctx, made.Value.Workbook, WriteOpenOptions{}, build)
		},
	}
}

// newSheet writes a sheet no workbook of [books] has, in two calls.
var newSheet = ops(addSheet("New"), rowsOp("New", "a", 1))

// runningWith counts the processes with an argument that holds text.
func runningWith(t *testing.T, text string) int {
	t.Helper()
	lines, err := filepath.Glob("/proc/[0-9]*/cmdline")
	if err != nil {
		t.Fatal(err)
	}
	n := 0
	for _, line := range lines {
		// A process that ended meanwhile has none.
		if args, _ := os.ReadFile(line); strings.Contains(string(args), text) {
			n++
		}
	}
	return n
}

// startedWith is [runningWith] once there is such a process, or 0 after 10
// seconds: exec.Cmd.Start can return before Linux has filled in the new
// process's cmdline, which is empty until then.
func startedWith(t *testing.T, text string) int {
	t.Helper()
	for deadline := time.Now().Add(10 * time.Second); time.Now().Before(deadline); time.Sleep(time.Millisecond) {
		if n := runningWith(t, text); n > 0 {
			return n
		}
	}
	return 0
}

func TestABuildThatDoesNotEndWellSavesNothingAndLeavesNothing(t *testing.T) {
	own := errors.New("the caller's own")
	for name, tc := range map[string]struct {
		leave func(*WriteSession) error
		want  outcome
	}{
		"an error": {func(*WriteSession) error { return own }, outcome{err: own, returned: true}},
		"an error after an error of an op": {func(session *WriteSession) error {
			if err := session.RawOp(map[string]any{"v": math.NaN()}); err == nil {
				t.Error("no error")
			}
			return own
		}, outcome{err: own, returned: true}},
		"an error after the engine stopped": {func(session *WriteSession) error {
			if err := session.RawOp(badOp); err != nil || !session.Stopped() {
				t.Errorf("error %v, or not stopped", err)
			}
			return own
		}, outcome{err: own, returned: true}},
		"a panic": {func(*WriteSession) error { panic("the caller's panic") }, outcome{panicked: "the caller's panic"}},
		"Goexit":  {func(*WriteSession) error { runtime.Goexit(); return nil }, outcome{}},
	} {
		t.Run(name, func(t *testing.T) {
			dir, tmp := t.TempDir(), t.TempDir()
			t.Setenv("TMPDIR", tmp)
			// A policy, so that every entry has a temporary folder.
			for entry, run := range books(context.Background(), t, engineWriter(t, map[string]any{"maxEntries": 1000}), dir) {
				var kept *WriteSession
				got := ending(run, func(session *WriteSession) error {
					kept = session
					if err := newSheet(session); err != nil {
						t.Error(err)
					}
					if running, folders := startedWith(t, tmp), entries(t, tmp); running != 1 || len(folders) != 1 {
						t.Errorf("%s: %d processes and the folders %v in build", entry, running, folders)
					}
					return tc.leave(session)
				})

				same(t, got, tc.want)
				same(t, runningWith(t, tmp), 0)
				same(t, entries(t, tmp), []string(nil))
				same(t, entries(t, dir), []string{"in.xlsx", "out.xlsx"})
				if text, _ := os.ReadFile(filepath.Join(dir, "out.xlsx")); string(text) != "before" {
					t.Errorf("%s: the output is %.20q", entry, text)
				}
				if err := kept.RawOp(addSheet("Late")); err != ErrSessionClosed || !kept.Stopped() {
					t.Errorf("%s: an op after build = %v, stopped %v", entry, err, kept.Stopped())
				}
			}
		})
	}
}

func TestAnOpThatIsNoJSONIsAnErrorTheSessionKeeps(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")
	var first, second, third error

	result, err := createTo(engineWriter(t, nil), path, WriteCreateOptions{})(func(session *WriteSession) error {
		if err := session.RawOp(addSheet("Sheet1")); err != nil {
			t.Error(err)
		}
		first = session.RawOp(rowsOp("Sheet1", 1, time.Second))
		second = session.RawOp(addSheet("Sheet2"))
		third = session.RawOp(map[string]any{"v": math.NaN()})
		if !session.Stopped() {
			t.Error("not stopped")
		}
		return nil
	})

	if first == nil || first.Error() != "xlsxgraft: call 1: RawOp: rows[0].cells[1]: the type time.Duration is not written as JSON: "+
		"give nil, a string, a bool, an integer, a finite float, a json.Number, a map[string]any or a []any" {
		t.Errorf("error = %v", first)
	}
	if second != first || third != first || err != first {
		t.Errorf("the errors after it are %v, %v and %v", second, third, err)
	}
	same(t, result, Result[*WriteOutput]{})
	same(t, entries(t, filepath.Dir(path)), []string(nil))
}

func TestAnOpOfAStoppedSessionIsNotLookedAt(t *testing.T) {
	var late error
	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), func(session *WriteSession) error {
		if err := session.RawOp(badOp); err != nil || !session.Stopped() {
			t.Errorf("error %v, or not stopped", err)
		}
		late = session.RawOp(map[string]any{"v": math.NaN()})
		return nil
	})

	same(t, late, error(nil))
	same(t, result, stoppedBy(&WriteOutputStop{Call: 0}, noName(2)))
}

func TestTheStopCountsTheCallsFrom0(t *testing.T) {
	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), ops(addSheet("A"), addSheet("B"), badOp))

	same(t, result.Value.Stop, &WriteOutputStop{Call: 2})
}

// saveOp is the op that only the Writer sends.
var saveOp = map[string]any{"op": "save"}

const saveRefused = `xlsxgraft: call 1: RawOp: op: "save" is not the caller's to write: the Writer saves when build returns nil`

func TestASaveOfTheCallersIsAnErrorAndSavesNothingHoweverTheSessionEnds(t *testing.T) {
	own := errors.New("the caller's own")
	// The engine saves when its input ends after a save, so a save that was
	// sent is saved when ctx closes the input. Killing a script does not end
	// the engine the script started.
	engine := engineCLI(t)
	// The variable would take the place of the script.
	t.Setenv(envVar, "")
	for cli, path := range map[string]string{"the CLI": engine, "a script": fake(t, `"`+engine+`" "$@"`+"\nexit $?")} {
		writer, err := NewWriter(nil, WithCLI(path))
		if err != nil {
			t.Fatal(err)
		}
		for end, tc := range map[string]struct {
			leave func() error
			want  outcome
		}{
			"nil":      {func() error { return nil }, outcome{returned: true}},
			"an error": {func() error { return own }, outcome{err: own, returned: true}},
			"a panic":  {func() error { panic("the caller's panic") }, outcome{panicked: "the caller's panic"}},
			"Goexit":   {func() error { runtime.Goexit(); return nil }, outcome{}},
		} {
			for _, cancels := range []bool{true, false} {
				t.Run(fmt.Sprintf("%s, %s, canceled %v", cli, end, cancels), func(t *testing.T) {
					dir := t.TempDir()
					output := filepath.Join(dir, "out.xlsx")
					if err := os.WriteFile(output, []byte("before"), 0o600); err != nil {
						t.Fatal(err)
					}
					ctx, cancel := context.WithCancel(context.Background())
					defer cancel()
					var refused error

					got := ending(func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
						return writer.Create(ctx, output, WriteCreateOptions{}, build)
					}, func(session *WriteSession) error {
						if err := session.RawOp(addSheet("A")); err != nil {
							t.Error(err)
						}
						refused = session.RawOp(saveOp)
						if !session.Stopped() {
							t.Error("not stopped")
						}
						if cancels {
							cancel()
							time.Sleep(10 * time.Millisecond)
						}
						return tc.leave()
					})

					if refused == nil || refused.Error() != saveRefused {
						t.Errorf("the save = %v", refused)
					}
					want := tc.want
					if end == "nil" {
						want.err = refused
					}
					same(t, got, want)
					same(t, entries(t, dir), []string{"out.xlsx"})
					if text, _ := os.ReadFile(output); string(text) != "before" {
						t.Errorf("the output is %.20q", text)
					}
				})
			}
		}
	}
}

// recorded is what a session of build sends to the CLI, the blank lines after
// each send as "~".
func recorded(t *testing.T, build func(*WriteSession) error) string {
	t.Helper()
	path := filepath.Join(t.TempDir(), "stdin")
	_, _ = fakeWriter(t, nil, "cat > '"+path+"'; "+lines(savedNothing)).Create(context.Background(), "out.xlsx", WriteCreateOptions{}, build)
	stdin, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return strings.ReplaceAll(string(stdin), strings.Repeat(" ", 65536)+"\n"+strings.Repeat(" ", 8192)+"\n", "~")
}

func TestASessionThatDoesNotSaveSendsNoMoreLineNorTheOpsHeld(t *testing.T) {
	for name, last := range map[string]func(*WriteSession) error{
		"a save of the caller's, dropped": func(session *WriteSession) error { _ = session.RawOp(saveOp); return nil },
		"an error of build":               func(*WriteSession) error { return errors.New("own") },
	} {
		got := recorded(t, func(session *WriteSession) error {
			err := session.RawOp(addSheet("A"))
			if session.Stopped() {
				t.Error("stopped")
			}
			return errors.Join(err, session.RawOp(addSheet("Held")), last(session))
		})
		t.Run(name, func(t *testing.T) { same(t, got, `{"op":"create"}`+"\n"+`{"name":"A","op":"addSheet"}`+"\n~") })
	}
}

func TestTheOpsAreSentOnceTheyAre64KiB(t *testing.T) {
	first, second, save := `{"op":"create"}`+"\n", `{"name":"B","op":"addSheet"}`+"\n", `{"op":"save"}`+"\n"
	for held, between := range map[int]string{65535: "", 65536: "~"} {
		name := strings.Repeat("x", held-len(first)-len(`{"name":"","op":"addSheet"}`+"\n"))

		got := recorded(t, ops(addSheet(name), addSheet("B")))

		if want := first + `{"name":"` + name + `","op":"addSheet"}` + "\n" + between + second + "~" + save; got != want {
			t.Errorf("%d bytes held: got %d bytes, the first blank lines at %d; want %d, %d", held, len(got), strings.Index(got, "~"), len(want), strings.Index(want, "~"))
		}
	}
}

func TestStoppedIsTrueOnceTheContextIsDone(t *testing.T) {
	for name, tc := range map[string]struct {
		before func(*WriteSession) error
		// next is what an op after it returns, nil for the error before it.
		next error
		want error
	}{
		"nothing held": {func(session *WriteSession) error {
			if session.Stopped() {
				t.Error("stopped before ctx was done")
			}
			return nil
		}, context.Canceled, context.Canceled},
		"an op held":            {ops(addSheet("A")), context.Canceled, context.Canceled},
		"an error kept":         {ops(map[string]any{"v": math.NaN()}), nil, nil},
		"the engine stopped it": {func(session *WriteSession) error { _ = session.RawOp(badOp); session.Stopped(); return nil }, nil, context.Canceled},
	} {
		t.Run(name, func(t *testing.T) {
			ctx, cancel := context.WithCancel(context.Background())
			defer cancel()
			var kept, next error

			result, err := engineWriter(t, nil).CreateBytes(ctx, WriteCreateOptions{}, func(session *WriteSession) error {
				kept = tc.before(session)
				cancel()
				for range 2 {
					if !session.Stopped() {
						t.Error("not stopped")
					}
				}
				next = session.RawOp(addSheet("Next"))
				return nil
			})

			if tc.next != nil {
				same(t, next, tc.next)
			} else {
				same(t, next, kept)
			}
			if tc.want != nil {
				same(t, err, tc.want)
			} else {
				same(t, err, kept)
			}
			same(t, result, Result[*WriteOutput]{})
		})
	}
}

// within fails the test when what took more than limit since start.
func within(t *testing.T, start time.Time, limit time.Duration, what string) {
	t.Helper()
	if took := time.Since(start); took > limit {
		t.Errorf("%s took %v", what, took)
	}
}

func TestAContextDoneInBuildIsTheErrorAndNothingIsSaved(t *testing.T) {
	own := errors.New("the caller's own")
	fault := func(session *WriteSession) error { return session.RawOp(map[string]any{"v": math.NaN()}) }
	for name, tc := range map[string]struct {
		before, after func(*WriteSession) error
		want          func(error) bool
	}{
		"nothing more asked":      {want: func(err error) bool { return err == context.Canceled }},
		"the error of ctx itself": {after: func(*WriteSession) error { return context.Canceled }, want: func(err error) bool { return err == context.Canceled }},
		"an error of build's own": {after: func(*WriteSession) error { return own }, want: func(err error) bool { return err == own }},
		"an op sent, its error dropped": {
			after: func(session *WriteSession) error {
				if err := session.RawOp(addSheet("B")); err != nil {
					t.Errorf("an op that is not sent yet = %v", err)
				}
				if !session.Stopped() {
					t.Error("not stopped")
				}
				if err := session.RawOp(addSheet("C")); err != context.Canceled {
					t.Errorf("an op after it = %v", err)
				}
				return nil
			},
			want: func(err error) bool { return err == context.Canceled },
		},
		"an error of an op before it": {
			before: func(session *WriteSession) error { _ = fault(session); return nil },
			want:   func(err error) bool { return strings.HasPrefix(err.Error(), "xlsxgraft: call 2: RawOp: v: ") },
		},
		"a stop before it": {
			before: func(session *WriteSession) error {
				if err := session.RawOp(badOp); err != nil || !session.Stopped() {
					t.Errorf("error %v, or not stopped", err)
				}
				return nil
			},
			want: func(err error) bool { return err == context.Canceled },
		},
	} {
		t.Run(name, func(t *testing.T) {
			dir, tmp := t.TempDir(), t.TempDir()
			t.Setenv("TMPDIR", tmp)
			for entry := range books(context.Background(), t, engineWriter(t, nil), dir) {
				ctx, cancel := context.WithCancel(context.Background())
				run := books(ctx, t, engineWriter(t, map[string]any{"maxEntries": 1000}), dir)[entry]
				result, err := run(func(session *WriteSession) error {
					failed := newSheet(session)
					if tc.before != nil {
						failed = errors.Join(failed, tc.before(session))
					}
					cancel()
					if tc.after != nil {
						failed = tc.after(session)
					}
					return failed
				})

				if err == nil || !tc.want(err) {
					t.Errorf("%s: error = %v", entry, err)
				}
				same(t, result, Result[*WriteOutput]{})
				same(t, runningWith(t, tmp), 0)
				same(t, entries(t, tmp), []string(nil))
				if text, _ := os.ReadFile(filepath.Join(dir, "out.xlsx")); string(text) != "before" {
					t.Errorf("%s: the output is %.20q", entry, text)
				}
			}
		})
	}
}

func TestAContextDoneWhileAnOpWaitsToBeReadEndsTheSessionAtOnce(t *testing.T) {
	// The first reads nothing; the second is a script that leaves a process
	// holding the pipe, which killing the script does not end.
	for name, body := range map[string]string{"a CLI that hangs": "exec sleep 30", "a script that hangs": "sleep 5"} {
		t.Run(name, func(t *testing.T) {
			tmp := t.TempDir()
			t.Setenv("TMPDIR", tmp)
			writer := fakeWriter(t, nil, body)
			ctx, cancel := context.WithTimeout(context.Background(), 200*time.Millisecond)
			defer cancel()
			start := time.Now()
			var failed, after error

			result, err := writer.CreateBytes(ctx, WriteCreateOptions{}, func(session *WriteSession) error {
				failed = session.RawOp(map[string]any{"op": "addSheet", "name": strings.Repeat("x", 256<<10)})
				// Without stdin closed by ctx, the script's would end after the
				// second os/exec waits for its pipes.
				within(t, start, time.Second, "the op")
				after = session.RawOp(addSheet("B"))
				return nil
			})

			within(t, start, 4*time.Second, "the session")
			if failed != context.DeadlineExceeded || after != failed || err != failed {
				t.Errorf("the op gave %v, the next %v, the session %v", failed, after, err)
			}
			same(t, result, Result[*WriteOutput]{})
			same(t, entries(t, tmp), []string(nil))
		})
	}
}

func TestAContextDoneWhileTheOpsOfTheEndWaitIsTheError(t *testing.T) {
	writer := fakeWriter(t, nil, "exec sleep 30")
	ctx, cancel := context.WithTimeout(context.Background(), 200*time.Millisecond)
	defer cancel()

	// Held until build returns: less than 64 KiB, which the blank lines pass.
	result, err := writer.CreateBytes(ctx, WriteCreateOptions{}, sheet1)

	if err != context.DeadlineExceeded {
		t.Errorf("error = %v", err)
	}
	same(t, result, Result[*WriteOutput]{})
}

func TestAContextDoneWhileTheCLISavesIsTheErrorAndKillsIt(t *testing.T) {
	tmp := t.TempDir()
	t.Setenv("TMPDIR", tmp)
	for name, run := range map[string]func(context.Context, *Writer) (Result[*WriteOutput], error){
		"CreateBytes": func(ctx context.Context, writer *Writer) (Result[*WriteOutput], error) {
			return writer.CreateBytes(ctx, WriteCreateOptions{}, sheet1)
		},
		"OpenBytes": func(ctx context.Context, writer *Writer) (Result[*WriteOutput], error) {
			return writer.OpenBytes(ctx, []byte("PK"), WriteOpenOptions{}, sheet1)
		},
	} {
		// The file the engine writes the workbook to before it takes its name.
		writer := fakeWriter(t, nil, `while read -r line; do case "$line" in *'"save"'*) break;; esac; done
for a; do case "$a" in --output=*) touch "${a#--output=}" "$(dirname "${a#--output=}")/.xlsx-graft-1";; esac; done
exec sleep 30`)
		ctx, cancel := context.WithTimeout(context.Background(), 300*time.Millisecond)
		start := time.Now()

		result, err := run(ctx, writer)

		cancel()
		within(t, start, 3*time.Second, name)
		if err != context.DeadlineExceeded {
			t.Errorf("%s: error = %v", name, err)
		}
		same(t, result, Result[*WriteOutput]{})
		same(t, entries(t, tmp), []string(nil))
	}
}

func TestAContextDoneAfterTheWorkbookWasSavedIsTheResult(t *testing.T) {
	marker := filepath.Join(t.TempDir(), "saved")
	// The CLI has ended when marker is there; a process it left holds its
	// stdout, so the session is still waiting.
	writer := fakeWriter(t, nil, "cat >/dev/null\n"+lines(savedNothing)+"\n(sleep 0.3; touch '"+marker+"'; sleep 0.4) &\nexit 0")
	ctx, cancel := context.WithCancel(context.Background())
	go func() {
		defer cancel()
		for {
			if _, err := os.Stat(marker); err == nil {
				return
			}
			time.Sleep(5 * time.Millisecond)
		}
	}()

	result, err := writer.Create(ctx, "out.xlsx", WriteCreateOptions{}, ops())

	if err != nil || ctx.Err() == nil {
		t.Errorf("error %v, ctx %v", err, ctx.Err())
	}
	same(t, result, Result[*WriteOutput]{Success: true, Value: &WriteOutput{}})
}

// quietContext is a context whose end nothing but Err tells, so that a test
// decides what sees it: Err is nil until left calls of it were made, once
// armed.
type quietContext struct {
	context.Context
	armed bool
	left  int
	hooks int
}

func (c *quietContext) Err() error {
	if !c.armed {
		return nil
	}
	if c.left > 0 {
		c.left--
		return nil
	}
	return context.Canceled
}

// Done is never closed. It is not nil, which would be a context that cannot
// end, and that nothing hooks on.
func (c *quietContext) Done() <-chan struct{} {
	return make(chan struct{})
}

// AfterFunc is what context.AfterFunc calls: it counts the hooks there are.
func (c *quietContext) AfterFunc(func()) func() bool {
	c.hooks++
	return func() bool {
		c.hooks--
		return true
	}
}

func TestASendAfterTheContextIsDoneIsNotMade(t *testing.T) {
	ctx := &quietContext{Context: context.Background()}

	result, err := engineWriter(t, nil).CreateBytes(ctx, WriteCreateOptions{}, func(session *WriteSession) error {
		ctx.armed = true
		if !session.Stopped() {
			t.Error("the lines held were sent")
		}
		return nil
	})

	if err != context.Canceled {
		t.Errorf("error = %v", err)
	}
	same(t, result, Result[*WriteOutput]{})
}

func TestAWorkbookThatLacksTheOpsOfTheLastSendIsNotSaved(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")
	// ctx is done between the look at it when build returned and the send.
	ctx := &quietContext{Context: context.Background(), left: 1}

	result, err := engineWriter(t, nil).Create(ctx, path, WriteCreateOptions{}, func(session *WriteSession) error {
		err := session.RawOp(addSheet("Sent"))
		if session.Stopped() {
			t.Error("stopped")
		}
		err = errors.Join(err, session.RawOp(addSheet("Held")))
		ctx.armed = true
		return err
	})

	if err != context.Canceled {
		t.Errorf("error = %v", err)
	}
	same(t, result, Result[*WriteOutput]{})
	same(t, entries(t, filepath.Dir(path)), []string(nil))
}

func TestASessionThatEndedIsNotHeldByItsContext(t *testing.T) {
	ctx := &quietContext{Context: context.Background()}

	for _, build := range []func(*WriteSession) error{sheet1, ops(badOp), func(*WriteSession) error { return errors.New("own") }} {
		_, _ = engineWriter(t, nil).CreateBytes(ctx, WriteCreateOptions{}, func(session *WriteSession) error {
			same(t, ctx.hooks, 1)
			return build(session)
		})
		same(t, ctx.hooks, 0)
	}
}

func TestASessionThatCannotStartDoesNotCallBuildAndLeavesNothing(t *testing.T) {
	tmp := t.TempDir()
	t.Setenv("TMPDIR", tmp)
	t.Setenv(envVar, "")
	writer, err := NewWriter(map[string]any{}, WithCLI(filepath.Join(t.TempDir(), "nowhere")))
	if err != nil {
		t.Fatal(err)
	}
	done, cancel := context.WithCancel(context.Background())
	cancel()

	result, missing := writer.CreateBytes(context.Background(), WriteCreateOptions{}, notCalled(t))
	canceledResult, canceled := writer.CreateBytes(done, WriteCreateOptions{}, notCalled(t))
	_, before := fakeWriter(t, nil, "exit 0").Create(done, "out.xlsx", WriteCreateOptions{}, notCalled(t))

	var notFound *CLINotFoundError
	if !errors.As(missing, &notFound) || canceled != context.Canceled || before != context.Canceled {
		t.Errorf("errors: %v, %v, %v", missing, canceled, before)
	}
	same(t, []Result[*WriteOutput]{result, canceledResult}, make([]Result[*WriteOutput], 2))
	same(t, entries(t, tmp), []string(nil))
}

func TestACLIThatGaveNoResultIsExitStatusOrInvalidOutput(t *testing.T) {
	expected := `the CLI printed no JSON object with a boolean "ok" and the sheets, the styles part and the carried diagnostics of the workbook written`
	for name, tc := range map[string]struct {
		body string
		want Diagnostic
	}{
		"exit 3":            {lines(savedNothing) + "echo broken >&2; exit 3", problem("exit_status", "the CLI exited with status 3: broken")},
		"a signal":          {"kill -9 $$", problem("exit_status", "the CLI was killed by signal 9")},
		"exit 2, no object": {"echo usage >&2; exit 2", problem("exit_status", "the CLI exited with status 2: usage")},
		"exit 0, no object": {"cat >/dev/null; echo hello", problem("invalid_output", expected+": hello")},
		"no sheets":         {"cat >/dev/null; " + lines(`{"ok":true,"error":null,"diagnostics":[],"carriedDiagnostics":[],"stylesPart":null}`), problem("invalid_output", expected+`: {"ok":true,"error":null,"diagnostics":[],"carriedDiagnostics":[],"stylesPart":null}`)},
	} {
		called := false
		result := written(t, createTo(fakeWriter(t, nil, tc.body), "out.xlsx", WriteCreateOptions{}), func(*WriteSession) error {
			called = true
			return nil
		})

		t.Run(name, func(t *testing.T) { same(t, result, Result[*WriteOutput]{Error: &tc.want}) })
		same(t, called, true)
	}
}

func TestATemporaryFolderThatCannotBeMadeIsIoAndBuildIsNotCalled(t *testing.T) {
	t.Setenv("TMPDIR", filepath.Join(t.TempDir(), "missing"))
	ctx, plain, policed := context.Background(), engineWriter(t, nil), engineWriter(t, map[string]any{})

	create, err1 := plain.CreateBytes(ctx, WriteCreateOptions{}, notCalled(t))
	open, err2 := policed.OpenBytes(ctx, nil, WriteOpenOptions{}, notCalled(t))
	policy, err3 := policed.Create(ctx, "out.xlsx", WriteCreateOptions{}, notCalled(t))

	if err := errors.Join(err1, err2, err3); err != nil {
		t.Error(err)
	}
	for _, tc := range []struct {
		result Result[*WriteOutput]
		what   string
	}{{create, "the workbook"}, {open, "the workbook"}, {policy, "the policy"}} {
		if d := tc.result.Error; d == nil || d.Code != "io" || !strings.HasPrefix(d.Message, tc.what+" could not be written to a temporary file (") {
			t.Errorf("%s: error = %+v", tc.what, d)
		}
		tc.result.Error = nil
		same(t, tc.result, Result[*WriteOutput]{})
	}
}

func TestAFileThatCannotBeWrittenIsIoAndLeavesNoFolder(t *testing.T) {
	// So long that a folder in it has a path the system takes (4,095 bytes),
	// and a file in that folder does not.
	tmp := t.TempDir()
	for len(tmp) < 4073 {
		// A name takes 255 bytes at most, and one is not left for a last one.
		name := min(4073-len(tmp)-1, 200)
		if rest := 4073 - len(tmp) - 1 - name; rest == 1 {
			name--
		}
		tmp += "/" + strings.Repeat("d", name)
	}
	if err := os.MkdirAll(tmp, 0o700); err != nil {
		t.Fatal(err)
	}
	t.Setenv("TMPDIR", tmp)

	ctx, plain, policed := context.Background(), engineWriter(t, nil), engineWriter(t, map[string]any{})

	create, err1 := policed.Create(ctx, "out.xlsx", WriteCreateOptions{}, notCalled(t))
	createBytes, err2 := policed.CreateBytes(ctx, WriteCreateOptions{}, notCalled(t))
	openBytes, err3 := plain.OpenBytes(ctx, nil, WriteOpenOptions{}, notCalled(t))
	both, err4 := policed.OpenBytes(ctx, nil, WriteOpenOptions{}, notCalled(t))

	if err := errors.Join(err1, err2, err3, err4); err != nil {
		t.Error(err)
	}
	for _, tc := range []struct {
		result     Result[*WriteOutput]
		what, file string
	}{
		{create, "the policy", "policy.json"},
		{createBytes, "the policy", "policy.json"},
		{openBytes, "the workbook", "input.xlsx"},
		{both, "the policy", "policy.json"},
	} {
		if d := tc.result.Error; d == nil || d.Code != "io" || !strings.HasPrefix(d.Message, tc.what+" could not be written to a temporary file (") ||
			!strings.HasSuffix(d.Detail, tc.file+": file name too long)") {
			t.Errorf("%s: error = %+v", tc.file, d)
		}
	}
	same(t, entries(t, tmp), []string(nil))
}

func TestAWorkbookThatCannotBeReadBackIsIoWithTheDiagnostics(t *testing.T) {
	warned := `{"ok":true,"error":null,"diagnostics":[{"code":"w","message":"m","severity":"warn","args":{},"location":{},"decidedBy":null,"fix":null}],` + wroteNothing

	result := written(t, createBytes(fakeWriter(t, nil, "cat >/dev/null; "+lines(warned)), WriteCreateOptions{}), ops())

	if d := result.Error; d == nil || d.Code != "io" || !strings.HasPrefix(d.Message, "the workbook could not be read from the temporary file the CLI wrote it to (") {
		t.Errorf("error = %+v", d)
	}
	result.Error = nil
	same(t, result, Result[*WriteOutput]{Diagnostics: []Diagnostic{{Code: "w", Message: "m", Severity: "warn", Args: map[string]any{}, Location: map[string]any{}}}})
}

// record is a fake CLI's body that writes, to dir, its arguments one a line,
// a listing of the temporary folder and of the files in it, copies of them,
// and its stdin; then prints savedNothing.
func record(dir string) string {
	return `cd '` + dir + `'
printf '%s\n' "$@" > args
for a; do case "$a" in --policy=*) folder=$(dirname "${a#--policy=}");; esac; done
stat -c '%a %n' "$folder" "$folder"/* | sed "s,$folder,FOLDER," > modes
cp "$folder"/* .
cat > stdin
echo PKx > "$folder/output.xlsx"
` + lines(savedNothing)
}

func TestTheCLIGetsItsFilesItsArgumentsAndTheOps(t *testing.T) {
	dir := t.TempDir()
	writer := fakeWriter(t, map[string]any{"maxOpsLineBytes": 30000}, record(dir))
	date := time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)

	result, err := writer.OpenBytes(context.Background(), []byte("the input"), WriteOpenOptions{Modified: date, Rules: VerifyRules{
		Targets: []string{"excel 2016"}, BestEffort: []string{"a", "b"}, AllowFunctions: []string{"F"}, AllowParts: []string{"macro"}, FailOn: "warn",
	}}, func(session *WriteSession) error {
		for range 2 {
			if session.Stopped() {
				t.Error("stopped")
			}
		}
		return session.RawOp(addSheet("A"))
	})
	if err != nil {
		t.Fatal(err)
	}

	read := func(name string) string {
		data, err := os.ReadFile(filepath.Join(dir, name))
		if err != nil {
			t.Fatal(err)
		}
		return string(data)
	}
	args := strings.Split(read("args"), "\n")
	folder := filepath.Dir(strings.TrimPrefix(args[3], "--policy="))
	same(t, args, []string{"write", "--format", "json", "--policy=" + folder + "/policy.json", "--output=" + folder + "/output.xlsx", "--", folder + "/input.xlsx", ""})
	same(t, read("modes"), "700 FOLDER\n600 FOLDER/input.xlsx\n600 FOLDER/policy.json\n")
	same(t, read("policy.json"), `{"maxOpsLineBytes":30000}`)
	same(t, read("input.xlsx"), "the input")
	// More than a pipe (64 KiB) and the engine's buffer (8 KiB) hold, no line
	// longer than the policy takes.
	blank := strings.Repeat(" ", 30000) + "\n" + strings.Repeat(" ", 30000) + "\n" + strings.Repeat(" ", 13727) + "\n"
	same(t, len(blank), 72*1024+2)
	want := `{"op":"open","rules":{"bestEffort":["a","b"],"failOn":"warn","functions":{"allow":["F"]},"parts":{"allow":["macro"]},"targets":["excel 2016"]}}` + "\n" + blank +
		`{"name":"A","op":"addSheet"}` + "\n" + blank +
		`{"op":"save","properties":{"modified":"2026-01-02T03:04:05Z"}}` + "\n"
	if got := read("stdin"); got != want {
		t.Errorf("stdin = %q", strings.ReplaceAll(got, strings.Repeat(" ", 1000), "~"))
	}
	same(t, result, Result[*WriteOutput]{Success: true, Value: &WriteOutput{Workbook: []byte("PKx\n")}})
}

func TestAPathGoesToTheCLIAsItIsAndOptionsNotGivenAreLeftOut(t *testing.T) {
	dir, tmp := t.TempDir(), t.TempDir()
	t.Setenv("TMPDIR", tmp)
	needsNoFile := func(*WriteSession) error {
		same(t, entries(t, tmp), []string(nil))
		return nil
	}
	body := `printf '%s\n' "$@" > '` + dir + `/args'; cat > '` + dir + `/stdin'; ` + lines(savedNothing)
	writer := fakeWriter(t, nil, body)
	for _, tc := range []struct {
		run         func() error
		args, stdin string
	}{
		{func() error {
			_, err := writer.Open(context.Background(), "-in.xlsx", "-o ut.xlsx", WriteOpenOptions{}, needsNoFile)
			return err
		}, "write\n--format\njson\n--output=-o ut.xlsx\n--\n-in.xlsx\n", "{\"op\":\"open\"}\n~{\"op\":\"save\"}\n"},
		{func() error {
			_, err := writer.Create(context.Background(), "out.xlsx", WriteCreateOptions{Default: map[string]any{}, Created: time.Date(2026, 1, 1, 0, 0, 0, 0, time.UTC), Rules: VerifyRules{Targets: []string{}}}, needsNoFile)
			return err
		}, "write\n--format\njson\n--output=out.xlsx\n", "{\"default\":{},\"op\":\"create\"}\n~{\"op\":\"save\",\"properties\":{\"created\":\"2026-01-01T00:00:00Z\"}}\n"},
	} {
		if err := tc.run(); err != nil {
			t.Fatal(err)
		}
		args, _ := os.ReadFile(filepath.Join(dir, "args"))
		stdin, _ := os.ReadFile(filepath.Join(dir, "stdin"))
		same(t, string(args), tc.args)
		// Without a policy, a blank line is 64 KiB at most.
		same(t, strings.ReplaceAll(string(stdin), strings.Repeat(" ", 65536)+"\n"+strings.Repeat(" ", 8192)+"\n", "~"), tc.stdin)
	}
}

func TestGoroutinesMayWriteToOneSession(t *testing.T) {
	const each = 100
	late := make(chan error)
	release := make(chan struct{})

	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), func(session *WriteSession) error {
		var wg sync.WaitGroup
		for g := range 8 {
			wg.Go(func() {
				for i := range each {
					if err := session.RawOp(addSheet(fmt.Sprintf("S%d-%d", g, i))); err != nil {
						t.Error(err)
					}
					if i%50 == 0 && session.Stopped() {
						t.Error("stopped")
					}
				}
			})
		}
		go func() {
			<-release
			late <- session.RawOp(addSheet("Late"))
		}()
		wg.Wait()
		return nil
	})
	close(release)

	if err := <-late; err != ErrSessionClosed {
		t.Errorf("an op after build = %v", err)
	}
	var names []string
	for _, sheet := range result.Value.Sheets {
		names = append(names, sheet.Name)
	}
	slices.Sort(names)
	if !result.Success || len(slices.Compact(names)) != 8*each || slices.Contains(names, "Late") {
		t.Errorf("success %v, %d sheets", result.Success, len(names))
	}
}

func TestASessionIsClosedBeforeTheCallWaitsForTheCLI(t *testing.T) {
	// The CLI reads no more, so the session stops, and it ends a while later.
	writer := fakeWriter(t, nil, "exec <&-; sleep 0.5; "+lines(savedNothing))
	var kept *WriteSession
	late := make(chan error)

	written(t, createBytes(writer, WriteCreateOptions{}), func(session *WriteSession) error {
		kept = session
		if !session.Stopped() {
			t.Error("not stopped")
		}
		go func() {
			time.Sleep(200 * time.Millisecond)
			late <- kept.RawOp(addSheet("Late"))
		}()
		return nil
	})

	if err := <-late; err != ErrSessionClosed {
		t.Errorf("an op after build = %v", err)
	}
}

func TestOneWriterServesGoroutinesAndSessionsInsideASession(t *testing.T) {
	writer := engineWriter(t, map[string]any{"maxEntries": 1000})
	var wg sync.WaitGroup
	for range 4 {
		wg.Go(func() {
			var inner Result[*WriteOutput]
			outer, err := writer.CreateBytes(context.Background(), WriteCreateOptions{}, func(session *WriteSession) error {
				var err error
				inner, err = writer.CreateBytes(context.Background(), WriteCreateOptions{}, sheet1)
				return errors.Join(err, sheet1(session))
			})
			if err != nil || !outer.Success || !inner.Success {
				t.Errorf("outer %s, inner %s, error %v", shown(outer), shown(inner), err)
			}
		})
	}
	wg.Wait()
}

func TestASessionLeavesNoGoroutine(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	writer := engineWriter(t, nil)
	before := runtime.NumGoroutine()

	for _, build := range []func(*WriteSession) error{sheet1, ops(badOp), func(*WriteSession) error { return errors.New("own") }} {
		for range 5 {
			_, _ = writer.CreateBytes(ctx, WriteCreateOptions{}, build)
		}
	}

	for range 100 {
		if runtime.NumGoroutine() <= before {
			return
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Errorf("%d goroutines, %d before", runtime.NumGoroutine(), before)
}
