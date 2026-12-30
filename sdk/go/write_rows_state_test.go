package xlsxgraft

import (
	"context"
	"errors"
	"iter"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"
)

// A session while a row method reads its rows: it takes no other op, does not
// wait for the row method when build ends, and saves nothing unless the row
// method came to its end (docs/sdk.md § Writing in an SDK).

// unsaved runs build on a file that holds "before" and is not to change, and
// returns the error of the session, which must come with no result.
func unsaved(t *testing.T, build func(*WriteSession) error) error {
	t.Helper()
	path := filepath.Join(t.TempDir(), "out.xlsx")
	if err := os.WriteFile(path, []byte("before"), 0o600); err != nil {
		t.Fatal(err)
	}
	result, err := createTo(engineWriter(t, nil), path, WriteCreateOptions{})(build)
	same(t, result, Result[*WriteOutput]{})
	if text, _ := os.ReadFile(path); string(text) != "before" {
		t.Errorf("the output is %.20q", text)
	}
	return err
}

// otherOps are calls that no session takes while it reads rows. The rows of
// the last three must not be read.
func otherOps(t *testing.T) map[string]func(*WriteSession) error {
	return map[string]func(*WriteSession) error{
		`Cell("S", "A9")`: func(s *WriteSession) error { return s.Cell("S", "A9", 1, CellOptions{}) },
		// A mistake is not looked at.
		`Cell("T", "A1")`:  func(s *WriteSession) error { return s.Cell("T", "A1", decimal{}, CellOptions{}) },
		`AddSheet("U")`:    func(s *WriteSession) error { return s.AddSheet("U", AddSheetOptions{}) },
		`RawOp`:            func(s *WriteSession) error { return s.RawOp(addSheet("U")) },
		`Rows("T")`:        func(s *WriteSession) error { return s.Rows("T", notRead(t), RowsOptions{}) },
		`AppendRows("S")`:  func(s *WriteSession) error { return s.AppendRows("S", notRead(t), RowsOptions{}) },
		`ReplaceRows("T")`: func(s *WriteSession) error { return s.ReplaceRows("T", nil, RowsOptions{}) },
	}
}

// unfinished is the text of the error of a row method that had not finished.
func unfinished(why string) string {
	return "xlsxgraft: a row method had not finished reading its rows: " + why
}

// twoSheets is a build that adds the sheets S and T, and then calls build.
func twoSheets(build func(*WriteSession) error) func(*WriteSession) error {
	return do(ops(addSheet("S"), addSheet("T")), build)
}

func TestAnOpOfTheIteratorIsNotTakenAndNothingIsSavedThoughItDropsTheError(t *testing.T) {
	for name, op := range otherOps(t) {
		for when, after := range map[string]int{"before the first row": 0, "between two rows": 1, "after the last row": 3} {
			t.Run(name+" "+when, func(t *testing.T) {
				var first, second, rows, next error
				read := 0

				err := unsaved(t, twoSheets(func(s *WriteSession) error {
					rows = s.Rows("S", func(yield func(WriteRow, error) bool) {
						for i := range 4 {
							if i == after {
								first = op(s)
								second = s.Cell("S", "A9", 1, CellOptions{})
								if !s.Stopped() {
									t.Error("not stopped")
								}
							}
							if i == 3 {
								return
							}
							read++
							if !yield(WriteRow{Cells: []any{i}}, nil) {
								return
							}
						}
					}, RowsOptions{})
					next = s.AddSheet("V", AddSheetOptions{})
					return nil
				}))

				if want := unfinished(name + " was called: wait for the row method to return before another op"); first == nil || first.Error() != want {
					t.Errorf("got  %v\nwant %s", first, want)
				}
				if !errors.Is(first, ErrRowsUnfinished) || second != first || rows != first || next != first || err != first {
					t.Errorf("the next op gave %v, the row method %v, the op after it %v, the session %v", second, rows, next, err)
				}
				same(t, read, min(after+1, 3))
			})
		}
	}
}

// waiting are rows that give one row, and then wait: started is closed when
// they do, and they end once release is closed, with the row 2 when more, and
// with the count of the rows read in read.
type waiting struct {
	started, release chan struct{}
	more             bool
	read             int
}

func newWaiting(more bool) *waiting {
	return &waiting{started: make(chan struct{}), release: make(chan struct{}), more: more}
}

// begun waits until the first row was taken.
func (w *waiting) begun(t *testing.T) {
	t.Helper()
	select {
	case <-w.started:
	case <-time.After(10 * time.Second):
		t.Fatal("the rows are not read")
	}
}

func (w *waiting) rows(yield func(WriteRow, error) bool) {
	w.read++
	if !yield(WriteRow{Cells: []any{1}}, nil) {
		return
	}
	close(w.started)
	<-w.release
	for w.more {
		w.read++
		if !yield(WriteRow{Cells: []any{2}}, nil) {
			return
		}
	}
}

func TestAnOpOfAnotherGoroutineIsNotTakenWhileTheRowsWait(t *testing.T) {
	for name, op := range otherOps(t) {
		for _, more := range []bool{true, false} {
			var first, rows, next error
			wait := newWaiting(more)

			err := unsaved(t, twoSheets(func(s *WriteSession) error {
				done := make(chan error)
				go func() { done <- s.Rows("S", wait.rows, RowsOptions{}) }()
				wait.begun(t)
				if s.Stopped() {
					t.Error("stopped")
				}
				first = op(s)
				close(wait.release)
				rows = <-done
				next = s.AddSheet("V", AddSheetOptions{})
				return nil
			}))

			if !errors.Is(first, ErrRowsUnfinished) || !strings.Contains(first.Error(), ": "+name+" was called: ") {
				t.Errorf("%s = %v", name, first)
			}
			if rows != first || next != first || err != first {
				t.Errorf("%s: the row method gave %v, the op after it %v, the session %v", name, rows, next, err)
			}
			if want := map[bool]int{true: 2, false: 1}[more]; wait.read != want {
				t.Errorf("%s: %d rows were read, want %d", name, wait.read, want)
			}
		}
	}
}

func TestABuildThatEndsWhileTheRowsWaitDoesNotWaitForThem(t *testing.T) {
	own := errors.New("the caller's own")
	for name, tc := range map[string]struct {
		leave func(*WriteSession) error
		want  func(error) bool
	}{
		"nil":      {func(*WriteSession) error { return nil }, func(err error) bool { return errors.Is(err, ErrRowsUnfinished) }},
		"an error": {func(*WriteSession) error { return own }, func(err error) bool { return err == own }},
		"an error of another op, dropped": {
			func(s *WriteSession) error { _ = s.AddSheet("U", AddSheetOptions{}); return nil },
			func(err error) bool { return errors.Is(err, ErrRowsUnfinished) },
		},
	} {
		for _, more := range []bool{true, false} {
			before := runtime.NumGoroutine()
			wait := newWaiting(more)
			var kept *WriteSession
			left := make(chan error, 1)
			start := time.Now()

			err := unsaved(t, twoSheets(func(s *WriteSession) error {
				kept = s
				go func() { left <- s.Rows("S", wait.rows, RowsOptions{}) }()
				wait.begun(t)
				return tc.leave(s)
			}))

			within(t, start, 5*time.Second, name)
			if !tc.want(err) {
				t.Errorf("%s: error = %v", name, err)
			}
			if name == "nil" {
				same(t, err.Error(), unfinished("build returned nil: wait for the row method there"))
			}
			if !kept.Stopped() {
				t.Errorf("%s: not stopped", name)
			}
			close(wait.release)
			if err := <-left; err != ErrSessionClosed {
				t.Errorf("%s: the row method gave %v", name, err)
			}
			if want := map[bool]int{true: 2, false: 1}[more]; wait.read != want {
				t.Errorf("%s: %d rows were read, want %d", name, wait.read, want)
			}
			noMoreGoroutines(t, before)
		}
	}
}

// noMoreGoroutines waits until no more run than before.
func noMoreGoroutines(t *testing.T, before int) {
	t.Helper()
	for range 100 {
		if runtime.NumGoroutine() <= before {
			return
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Errorf("%d goroutines, %d before", runtime.NumGoroutine(), before)
}

func TestARowMethodLeftByAPanicOrGoexitSavesNothing(t *testing.T) {
	leaving := func(leave func()) iter.Seq2[WriteRow, error] {
		return func(yield func(WriteRow, error) bool) {
			yield(WriteRow{Cells: []any{1}}, nil)
			leave()
		}
	}
	left := unfinished("a panic or runtime.Goexit left it")
	next := func(s *WriteSession) string {
		if !s.Stopped() {
			t.Error("not stopped")
		}
		return s.AddSheet("U", AddSheetOptions{}).Error()
	}

	panicked := unsaved(t, twoSheets(func(s *WriteSession) error {
		defer func() {
			same(t, recover(), any("the iterator's panic"))
			same(t, next(s), left)
		}()
		return s.Rows("S", leaving(func() { panic("the iterator's panic") }), RowsOptions{})
	}))
	exited := unsaved(t, twoSheets(func(s *WriteSession) error {
		done := make(chan struct{})
		go func() {
			defer close(done)
			_ = s.Rows("S", leaving(runtime.Goexit), RowsOptions{})
			t.Error("the row method returned")
		}()
		<-done
		same(t, next(s), left)
		return nil
	}))

	for _, err := range []error{panicked, exited} {
		if !errors.Is(err, ErrRowsUnfinished) || err.Error() != left {
			t.Errorf("error = %v", err)
		}
	}
}

func TestAPanicOrGoexitOfTheRowsGoesOnThroughTheCall(t *testing.T) {
	for name, tc := range map[string]struct {
		leave func()
		want  outcome
	}{
		"a panic": {func() { panic("the iterator's panic") }, outcome{panicked: "the iterator's panic"}},
		"Goexit":  {runtime.Goexit, outcome{}},
	} {
		dir := t.TempDir()
		got := ending(createTo(engineWriter(t, nil), filepath.Join(dir, "out.xlsx"), WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
			return s.Rows("S", func(func(WriteRow, error) bool) { tc.leave() }, RowsOptions{})
		}))
		t.Run(name, func(t *testing.T) {
			same(t, got, tc.want)
			same(t, entries(t, dir), []string(nil))
		})
	}
}

// ownError is an error of the caller's, which must come back as it is.
type ownError struct{ text string }

func (e *ownError) Error() string { return e.text }

func TestAnErrorOfTheRowsIsReturnedAsItIsAndNothingIsSaved(t *testing.T) {
	own := &ownError{"the database is gone"}
	var rows, next error
	read := 0

	err := unsaved(t, oneSheet(func(s *WriteSession) error {
		rows = s.Rows("S", func(yield func(WriteRow, error) bool) {
			for i := range 10_000 {
				read++
				if i == 5000 && !yield(WriteRow{Cells: []any{decimal{}}}, own) {
					return
				}
				if !yield(WriteRow{Cells: []any{i}}, nil) {
					t.Error("the rows ended before their error")
					return
				}
			}
		}, RowsOptions{})
		next = s.AddSheet("T", AddSheetOptions{})
		return nil
	}))

	if rows != error(own) || next != rows || err != rows {
		t.Errorf("the row method gave %v, the op after it %v, the session %v", rows, next, err)
	}
	same(t, read, 5001)
}

func TestStoppedIsTrueWhileRowsWaitOnceTheContextIsDone(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	var rows error

	result, err := engineWriter(t, nil).CreateBytes(ctx, WriteCreateOptions{}, oneSheet(func(s *WriteSession) error {
		rows = s.Rows("S", func(yield func(WriteRow, error) bool) {
			if s.Stopped() {
				t.Error("stopped before ctx was done")
			}
			cancel()
			if !s.Stopped() {
				t.Error("not stopped")
			}
			if yield(WriteRow{}, nil) {
				t.Error("a row was taken")
			}
		}, RowsOptions{})
		return nil
	}))

	if rows != context.Canceled || err != rows {
		t.Errorf("the row method gave %v, the session %v", rows, err)
	}
	same(t, result, Result[*WriteOutput]{})
}

func TestThePanicOfAnIteratorThatWasStoppedDoesNotTakeThePlaceOfTheReason(t *testing.T) {
	own := errors.New("the caller's own")

	err := unsaved(t, oneSheet(func(s *WriteSession) error {
		defer func() { same(t, recover(), any("cleaning up")) }()
		return s.Rows("S", func(yield func(WriteRow, error) bool) {
			defer func() { panic("cleaning up") }()
			yield(WriteRow{}, own)
		}, RowsOptions{})
	}))

	if err != own {
		t.Errorf("error = %v", err)
	}
}

func TestTheSessionTakesOpsAgainOnceTheRowsEnded(t *testing.T) {
	var kept *WriteSession
	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), func(s *WriteSession) error {
		kept = s
		err := s.AddSheet("S", AddSheetOptions{})
		for i := range 3 {
			err = errors.Join(err, s.Rows("S", RowsOf([]any{i}), RowsOptions{}))
			if s.Stopped() {
				t.Error("stopped")
			}
		}
		return errors.Join(err, s.Cell("S", "B3", "b", CellOptions{}))
	})

	same(t, result.Success, false)
	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 4}})
	same(t, result.Diagnostics[0].Args["reason"], "cell_behind_rows")
	if err := kept.Rows("S", notRead(t), RowsOptions{}); err != ErrSessionClosed {
		t.Errorf("a row method after build = %v", err)
	}
}
