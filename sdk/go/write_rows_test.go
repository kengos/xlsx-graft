package xlsxgraft

import (
	"context"
	"errors"
	"fmt"
	"iter"
	"math"
	"path/filepath"
	"reflect"
	"runtime"
	"strings"
	"testing"
	"time"
)

// The row methods of a session against the real CLI: the rows they write, read
// back, the row the engine stops at, and what a session holds of many rows.

// numbers are the rows [from], [from+1] and so on, count of them. read is how
// many were given, and ended whether the function came to its end.
type numbers struct {
	from, count int
	read        int
	ended       bool
}

func (n *numbers) rows(yield func(WriteRow, error) bool) {
	defer func() { n.ended = true }()
	for i := range n.count {
		n.read++
		if !yield(WriteRow{Cells: []any{n.from + i}}, nil) {
			return
		}
	}
}

// oneSheet is a build that adds the sheet S, and then calls build.
func oneSheet(build func(*WriteSession) error) func(*WriteSession) error {
	return do(func(s *WriteSession) error { return s.AddSheet("S", AddSheetOptions{}) }, build)
}

func TestTheRowsOfANewSheetAreWritten(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), oneSheet(do(
		func(s *WriteSession) error {
			return s.Style("day", StyleFormat{NumberFormat: new("yyyy-mm-dd")})
		},
		func(s *WriteSession) error {
			return s.Rows("S", RowsOf([]any{"Item", "Day"}, []any{"007", Date{2024, 1, 30}, true, nil, 1.5}), RowsOptions{})
		},
		func(s *WriteSession) error {
			return s.Rows("S", RowsOf(
				WriteRow{Number: new(4), Cells: []any{Text("a"), "2024-01-31", Formula{Text: "1+1", Result: 2}, Cell{Style: "day"}}},
				WriteRow{Height: new(0.0)},
				WriteRow{Height: new(30.5), Cells: []any{Cell{Value: 3, Style: "day"}}},
			), RowsOptions{Columns: []Column{{}, {Type: new("date"), Style: new("day")}}})
		},
	)))

	want := saved(nil, WriteOutputSheet{Name: "S", Added: true, FirstRow: new(1), LastRow: new(6)})
	want.Value.StylesPart = &WriteOutputStylesPart{CellFormats: 2, CellFormatsAdded: 1}
	same(t, result, want)
	same(t, contents(t, path), []string{"S: 1[Item Day] 2[007 45321 true <nil> 1.5] 4[a 2024-01-31 2 <nil>] 5[] 6[1900-01-03]"})
	holds(t, path, sheetPath(t, path, "S"), `ht="0"`, `ht="30.5"`)
}

func TestTheRowsOfAnOpenedSheetAreAppendedAndReplaced(t *testing.T) {
	dir := t.TempDir()
	in, out := filepath.Join(dir, "in.xlsx"), filepath.Join(dir, "out.xlsx")
	writer := engineWriter(t, nil)
	written(t, createTo(writer, in, WriteCreateOptions{}), ops(addSheet("A"), rowsOp("A", "a"), addSheet("B"), rowsOp("B", "b"), addSheet("C"), rowsOp("C", "c")))

	result, err := writer.Open(context.Background(), in, out, WriteOpenOptions{}, do(
		func(s *WriteSession) error { return s.AppendRows("A", RowsOf([]any{1}, []any{2}), RowsOptions{}) },
		func(s *WriteSession) error { return s.ReplaceRows("B", RowsOf([]any{1}, []any{2}), RowsOptions{}) },
		func(s *WriteSession) error { return s.ReplaceRows("B", RowsOf([]any{3}), RowsOptions{}) },
		func(s *WriteSession) error { return s.ReplaceRows("C", RowsOf[[]any](), RowsOptions{}) },
	))
	if err != nil {
		t.Fatal(err)
	}

	same(t, result, saved(nil,
		WriteOutputSheet{Name: "A", FirstRow: new(2), LastRow: new(3), RowsOp: new("appendRows")},
		WriteOutputSheet{Name: "B", FirstRow: new(1), LastRow: new(3), RowsOp: new("replaceRows")},
		WriteOutputSheet{Name: "C", RowsOp: new("replaceRows")},
	))
	same(t, contents(t, out), []string{"A: 1[a] 2[1] 3[2]", "B: 1[1] 2[2] 3[3]", "C:"})
}

func TestManyRowsAreWrittenAsOneSequence(t *testing.T) {
	dir := t.TempDir()
	in, out := filepath.Join(dir, "in.xlsx"), filepath.Join(dir, "out.xlsx")
	writer := engineWriter(t, nil)
	first, second := &numbers{count: 5000}, &numbers{from: 5000, count: 5000}

	written(t, createTo(writer, in, WriteCreateOptions{}), oneSheet(do(
		func(s *WriteSession) error { return s.Rows("S", first.rows, RowsOptions{}) },
		func(s *WriteSession) error { return s.Rows("S", second.rows, RowsOptions{}) },
	)))
	result, err := writer.Open(context.Background(), in, out, WriteOpenOptions{}, func(s *WriteSession) error {
		return s.ReplaceRows("S", (&numbers{from: 5, count: 9000}).rows, RowsOptions{})
	})
	if err != nil || !result.Success {
		t.Fatalf("result %s, error %v", shown(result), err)
	}

	for path, want := range map[string]*numbers{in: {count: 10000}, out: {from: 5, count: 9000}} {
		var text strings.Builder
		text.WriteString("S:")
		for i := range want.count {
			fmt.Fprintf(&text, " %d[%d]", i+1, want.from+i)
		}
		if got := contents(t, path); len(got) != 1 || got[0] != text.String() {
			t.Errorf("%s: read %.200q", filepath.Base(path), got)
		}
	}
}

func TestAZeroValueInARowIsSentAndTheEngineRefusesIt(t *testing.T) {
	for name, tc := range map[string]struct {
		row             WriteRow
		columns         []Column
		reason, pointer string
		item            *int
	}{
		"Number":               {WriteRow{Number: new(0)}, nil, "out_of_range", "/rows/1/row", new(1)},
		"Column.Type":          {WriteRow{}, []Column{{}, {Type: new("")}}, "unknown_value", "/columns/1/type", nil},
		"Column.Style":         {WriteRow{}, []Column{{Style: new("")}}, "style_undeclared", "/columns/0/style", nil},
		"Cell without a Style": {WriteRow{Cells: []any{1, Cell{Value: 1}}}, nil, "style_undeclared", "/rows/1/cells/1", new(1)},
		"Cell{}":               {WriteRow{Cells: []any{Cell{}}}, nil, "style_undeclared", "/rows/1/cells/0", new(1)},
	} {
		t.Run(name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "out.xlsx")

			result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
				return s.Rows("S", RowsOf(WriteRow{}, tc.row), RowsOptions{Columns: tc.columns})
			}))

			same(t, result.Success, false)
			same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 1, Item: tc.item}})
			if len(result.Diagnostics) != 1 {
				t.Fatalf("result = %s", shown(result))
			}
			d := result.Diagnostics[0]
			same(t, []any{d.Args["reason"], d.Location["pointer"]}, []any{tc.reason, tc.pointer})
			same(t, entries(t, filepath.Dir(path)), []string(nil))
		})
	}
}

func TestTheStopInTheMiddleOfManyRowsIsTheRowAndNoMoreAreRead(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")
	const bad = 50_000
	read, ended := 0, false

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), oneSheet(do(
		func(s *WriteSession) error { return s.Rows("S", RowsOf([]any{"before"}), RowsOptions{}) },
		func(s *WriteSession) error {
			err := s.Rows("S", func(yield func(WriteRow, error) bool) {
				defer func() { ended = true }()
				for i := range 1_000_000 {
					read++
					row := WriteRow{Cells: []any{i}}
					if i == bad {
						row.Cells = []any{0, map[string]any{"noSuch": 1}}
					}
					if !yield(row, nil) {
						return
					}
				}
			}, RowsOptions{})
			if !s.Stopped() {
				t.Error("not stopped")
			}
			return err
		},
		func(s *WriteSession) error { return s.Rows("S", notRead(t), RowsOptions{}) },
	)))

	same(t, result.Success, false)
	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 2, Item: new(bad)}})
	same(t, result.Diagnostics[0].Args["reason"], "unknown_key")
	// The rows of the op line that has the row, and the one that completed it.
	if read <= bad+1 || read > bad+4000 || !ended {
		t.Errorf("%d rows were read, ended %v", read, ended)
	}
	same(t, entries(t, filepath.Dir(path)), []string(nil))
}

func TestTheStopAtARowOfARawOpHasNoItem(t *testing.T) {
	op := map[string]any{"op": "rows", "sheet": "S", "rows": []any{map[string]any{"cells": []any{}}, map[string]any{}}}

	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), ops(addSheet("S"), op))

	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 1}})
	same(t, result.Diagnostics[0].Location["pointer"], any("/rows/1"))
}

// notRead are rows that must not be read.
func notRead(t *testing.T) iter.Seq2[WriteRow, error] {
	return func(func(WriteRow, error) bool) { t.Error("the rows were read") }
}

func TestARowMethodSendsTheOpsHeldAndReadsNoRowOnceTheSessionStopped(t *testing.T) {
	for name, asks := range map[string]bool{"Stopped was asked": true, "Stopped was not asked": false} {
		result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), func(session *WriteSession) error {
			if err := session.RawOp(badOp); err != nil || asks && !session.Stopped() {
				t.Errorf("error %v, or not stopped", err)
			}
			err := errors.Join(
				session.Rows("S", notRead(t), RowsOptions{}),
				session.AppendRows("S", notRead(t), RowsOptions{}),
				session.ReplaceRows("S", nil, RowsOptions{Columns: []Column{{Type: new("\xff")}}}),
			)
			if err != nil {
				t.Errorf("%s: a row method of a stopped session = %v", name, err)
			}
			return nil
		})

		t.Run(name, func(t *testing.T) { same(t, result, stoppedBy(&WriteOutputStop{Call: 0}, noName(2))) })
	}
}

func TestARowThatAloneIsLongerThanTheEngineTakesIsTheCallAndNoRow(t *testing.T) {
	result := written(t, createBytes(engineWriter(t, map[string]any{"maxOpsLineBytes": 100}), WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
		return s.Rows("S", RowsOf([]any{1}, []any{strings.Repeat("a", 100)}, []any{2}), RowsOptions{})
	}))

	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 1}})
	same(t, result.Diagnostics[0].Args["reason"], "too_large")
}

func TestARowLongerThan64KiBIsWritten(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")
	cells := make([]any, 16384)
	for i := range cells {
		cells[i] = "abcdefgh"
	}

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
		return s.Rows("S", RowsOf([]any{1}, cells, []any{2}), RowsOptions{})
	}))

	same(t, result, saved(nil, WriteOutputSheet{Name: "S", Added: true, FirstRow: new(1), LastRow: new(3)}))
	same(t, contents(t, path), []string{fmt.Sprintf("S: 1[1] 2%v 3[2]", cells)})
}

func TestAsManyEmptyRowsAsASheetHasAreTakenAndOneMoreIsNot(t *testing.T) {
	read := 0
	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
		return s.Rows("S", func(yield func(WriteRow, error) bool) {
			for range 1<<20 + 1 {
				read++
				if !yield(WriteRow{}, nil) {
					return
				}
			}
		}, RowsOptions{})
	}))

	same(t, read, 1<<20+1)
	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 1, Item: new(1 << 20)}})
	same(t, result.Diagnostics[0].Args["reason"], "out_of_range")
}

func TestTheHeapDoesNotGrowWithTheRows(t *testing.T) {
	heap := func() int64 {
		runtime.GC()
		var stats runtime.MemStats
		runtime.ReadMemStats(&stats)
		return int64(stats.HeapAlloc)
	}
	var early, late int64
	const count = 150_000

	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
		return s.Rows("S", func(yield func(WriteRow, error) bool) {
			for i := range count {
				switch i {
				case 10_000:
					early = heap()
				case count - 1:
					late = heap()
				}
				if !yield(WriteRow{Cells: []any{i, "a text of some length"}}, nil) {
					return
				}
			}
		}, RowsOptions{})
	}))

	same(t, result.Value.Sheets, []WriteOutputSheet{{Name: "S", Added: true, FirstRow: new(1), LastRow: new(count)}})
	t.Logf("%d bytes after 10,000 rows, %d after %d", early, late, count)
	// The 140,000 rows between the two are 6 MB of JSON.
	if late-early > 1<<19 {
		t.Errorf("%d bytes after 10,000 rows, %d after %d", early, late, count)
	}
}

func TestTheRowsOfAnotherWorkbookAreCopiedWhileTheyAreRead(t *testing.T) {
	path, source := filepath.Join(t.TempDir(), "out.xlsx"), "../../fixtures/table.xlsx"
	opts := []Option{WithCLI(engineCLI(t))}

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
		read, err := Open(context.Background(), source, func(book *Book) (int, error) {
			count := 0
			return count, s.Rows("S", func(yield func(WriteRow, error) bool) {
				rows := book.SheetAt(0).Rows()
				defer rows.Close()
				for rows.Next() {
					// Nor does asking another sheet of the book stop anything.
					if _, err := book.Sheets(); err != nil {
						yield(WriteRow{}, err)
						return
					}
					row := rows.Row()
					if !yield(WriteRow{Number: &row.Number, Cells: row.Values}, nil) {
						return
					}
				}
				if err := rows.Err(); err != nil {
					yield(WriteRow{}, err)
				}
			}, RowsOptions{})
		}, opts...)
		if err == nil && !read.Success {
			t.Errorf("read %+v", read)
		}
		return err
	}))

	if !result.Success {
		t.Fatalf("result = %s", shown(result))
	}
	_, want, _ := strings.Cut(contents(t, source)[0], ":")
	same(t, contents(t, path), []string{"S:" + want})
	if !strings.Contains(want, " 2[") {
		t.Errorf("the source has %q", want)
	}
}

func TestOneReadIsWrittenToTwoSheetsInBatches(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), func(s *WriteSession) error {
		names := []string{"Even", "Odd"}
		var batches [2][][]any
		err := errors.Join(s.AddSheet(names[0], AddSheetOptions{}), s.AddSheet(names[1], AddSheetOptions{}))
		for i := range 10 {
			batches[i%2] = append(batches[i%2], []any{i})
			if len(batches[i%2]) == 3 {
				err = errors.Join(err, s.Rows(names[i%2], RowsOf(batches[i%2]...), RowsOptions{}))
				// Both the slice and its rows may be used again.
				batches[i%2] = batches[i%2][:0]
			}
		}
		for i, name := range names {
			err = errors.Join(err, s.Rows(name, RowsOf(batches[i]...), RowsOptions{}))
		}
		return err
	})

	same(t, result.Success, true)
	same(t, contents(t, path), []string{"Even: 1[0] 2[2] 3[4] 4[6] 5[8]", "Odd: 1[1] 2[3] 3[5] 4[7] 5[9]"})
}

func TestTheCellsOfARowMayBeUsedAgainForTheNext(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")

	written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
		return s.Rows("S", func(yield func(WriteRow, error) bool) {
			cells := make([]any, 1)
			for i := range 3 {
				cells[0] = i
				if !yield(WriteRow{Cells: cells}, nil) {
					return
				}
			}
		}, RowsOptions{})
	}))

	same(t, contents(t, path), []string{"S: 1[0] 2[1] 3[2]"})
}

func TestRowsOfStopsWhenNoMoreAreTakenAndMayBeReadTwice(t *testing.T) {
	rows := RowsOf([]any{1}, []any{2}, []any{3})
	for range 2 {
		var got []WriteRow
		for row, err := range rows {
			if err != nil {
				t.Error(err)
			}
			if got = append(got, row); len(got) == 2 {
				break
			}
		}
		if want := []WriteRow{{Cells: []any{1}}, {Cells: []any{2}}}; !reflect.DeepEqual(got, want) {
			t.Errorf("got %v", got)
		}
	}
}

func TestAValueNoRowTakesIsAnErrorThatNamesTheRowAndTheCell(t *testing.T) {
	at := func(index int, bad WriteRow) iter.Seq2[WriteRow, error] {
		return func(yield func(WriteRow, error) bool) {
			for i := 0; ; i++ {
				row := WriteRow{Cells: []any{i}}
				if i == index {
					row = bad
				}
				if !yield(row, nil) {
					return
				}
				if i >= index {
					t.Error("a row was read after the error")
				}
			}
		}
	}
	cells := func(values ...any) WriteRow { return WriteRow{Cells: values} }
	none := RowsOptions{}
	utf8 := "a string that is not UTF-8"
	nan := math.NaN()
	for want, call := range map[string]func(*WriteSession) error{
		`Rows("Sales"): rows[3].cells[2]: a xlsxgraft.decimal is no cell value: give a float64 or a string`: func(s *WriteSession) error {
			return s.Rows("Sales", at(3, cells(1, nil, decimal{})), none)
		},
		// Rows of the op lines sent before count too.
		`AppendRows("Sales"): rows[9000].cells[0]: a []string is no cell value: give one value for each cell`: func(s *WriteSession) error {
			return s.AppendRows("Sales", at(9000, cells([]string{"a"})), none)
		},
		`ReplaceRows("Sales"): rows[0].cells[1]: NaN is not a number JSON has`: func(s *WriteSession) error {
			return s.ReplaceRows("Sales", at(0, cells(1, nan)), none)
		},
		`Rows("Sales"): rows[0].cells[0]: ` + utf8:        func(s *WriteSession) error { return s.Rows("Sales", at(0, cells("\xff")), none) },
		`Rows("Sales"): rows[0].cells[0].string: ` + utf8: func(s *WriteSession) error { return s.Rows("Sales", at(0, cells(Text("\xff"))), none) },
		`Rows("Sales"): rows[1].height: NaN is not a number JSON has`: func(s *WriteSession) error {
			return s.Rows("Sales", at(1, WriteRow{Height: &nan}), none)
		},
		`Rows("Sales"): columns[1].type: ` + utf8: func(s *WriteSession) error {
			return s.Rows("Sales", notRead(t), RowsOptions{Columns: []Column{{}, {Type: new("\xff")}}})
		},
		`Rows(""): sheet: ` + utf8: func(s *WriteSession) error { return s.Rows("\xff", notRead(t), none) },
		`Rows("Sales"): the rows are nil: give RowsOf[[]any]() for none`: func(s *WriteSession) error {
			return s.Rows("Sales", nil, none)
		},
	} {
		var first, second error
		result, err := fakeBytes(t, func(session *WriteSession) error {
			if err := session.AddSheet("Sales", AddSheetOptions{}); err != nil {
				t.Error(err)
			}
			first = call(session)
			second = session.Rows("Sales", notRead(t), none)
			return nil
		})

		if first == nil || first.Error() != "xlsxgraft: call 1: "+want {
			t.Errorf("got  %v\nwant %s", first, want)
		}
		if first == nil || second != first || err != first {
			t.Errorf("%s: the next row method gave %v, and the session %v", want, second, err)
		}
		same(t, result, Result[*WriteOutput]{})
	}
}

// fakeBytes is what a session of build comes to on a CLI that takes every op.
func fakeBytes(t *testing.T, build func(*WriteSession) error) (Result[*WriteOutput], error) {
	t.Helper()
	return createBytes(fakeWriter(t, nil, "cat > /dev/null; "+lines(savedNothing)), WriteCreateOptions{})(build)
}

func TestAContextDoneWhileRowsAreReadEndsThemAtTheNextSend(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	path := filepath.Join(t.TempDir(), "out.xlsx")
	many := &numbers{count: 1_000_000}
	var failed error

	result, err := engineWriter(t, nil).Create(ctx, path, WriteCreateOptions{}, oneSheet(func(s *WriteSession) error {
		failed = s.Rows("S", func(yield func(WriteRow, error) bool) {
			many.rows(func(row WriteRow, err error) bool {
				if many.read == 10_000 {
					cancel()
				}
				return yield(row, err)
			})
		}, RowsOptions{})
		return nil
	}))

	if failed != context.Canceled || err != failed {
		t.Errorf("the rows gave %v, the session %v", failed, err)
	}
	same(t, result, Result[*WriteOutput]{})
	if many.read > 14_000 || !many.ended {
		t.Errorf("%d rows were read, ended %v", many.read, many.ended)
	}
	same(t, entries(t, filepath.Dir(path)), []string(nil))
}

func TestTheRowsMayComeThroughAChannel(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")
	values := make(chan int)
	go func() {
		defer close(values)
		for i := range 3 {
			time.Sleep(time.Millisecond)
			values <- i
		}
	}()

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), oneSheet(func(s *WriteSession) error {
		// On a goroutine of its own, which build waits for.
		done := make(chan error)
		go func() {
			done <- s.Rows("S", func(yield func(WriteRow, error) bool) {
				for value := range values {
					if !yield(WriteRow{Cells: []any{value}}, nil) {
						return
					}
				}
			}, RowsOptions{})
		}()
		err := <-done
		return errors.Join(err, s.Cell("S", "A4", "after", CellOptions{}))
	}))

	same(t, result.Success, true)
	same(t, contents(t, path), []string{"S: 1[0] 2[1] 3[2] 4[after]"})
}
