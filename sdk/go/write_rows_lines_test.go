package xlsxgraft

import (
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"strconv"
	"strings"
	"testing"
	"time"
)

// How the rows of a call are split into the lines of ops, seen by a CLI that
// records its input (docs/sdk.md § Writing in an SDK, Rows in chunks).

// sendsOf are the op lines of each send of a session of build on a writer for
// policy; the blank lines after a send end it.
func sendsOf(t *testing.T, policy map[string]any, build func(*WriteSession) error) [][]string {
	t.Helper()
	file := filepath.Join(t.TempDir(), "stdin")
	written(t, createTo(fakeWriter(t, policy, "cat > '"+file+"'; "+lines(savedNothing)), "out.xlsx", WriteCreateOptions{}), build)
	stdin, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	var sends [][]string
	blank := true
	for line := range strings.Lines(string(stdin)) {
		line = strings.TrimSuffix(line, "\n")
		wasBlank := blank
		if blank = strings.Trim(line, " ") == ""; blank {
			continue
		}
		if wasBlank {
			sends = append(sends, nil)
		}
		sends[len(sends)-1] = append(sends[len(sends)-1], line)
	}
	return sends
}

// opOf is the line of the op name on the sheet S whose rows hold one of values
// each.
func opOf(name string, values ...int) string {
	var rows []string
	for _, value := range values {
		rows = append(rows, fmt.Sprintf(`{"cells":[%d]}`, value))
	}
	return `{"op":"` + name + `","sheet":"S","rows":[` + strings.Join(rows, ",") + `]}`
}

// limited is a policy that takes lines of limit bytes.
func limited(limit int) map[string]any {
	return map[string]any{"maxOpsLineBytes": limit}
}

const createLine, saveLine = `{"op":"create"}`, `{"op":"save"}`

func Test100000RowsAreSentInOpLinesOfAtMost64KiBEachInASendOfItsOwn(t *testing.T) {
	sends := sendsOf(t, nil, do(
		func(s *WriteSession) error { return s.AddSheet("Sheet1", AddSheetOptions{}) },
		func(s *WriteSession) error {
			return s.Rows("Sheet1", (&numbers{count: 100_000}).rows, RowsOptions{Columns: []Column{{Type: new("number")}}})
		},
	))

	if len(sends) != 30 {
		t.Fatalf("%d sends", len(sends))
	}
	same(t, sends[0], []string{createLine, `{"name":"Sheet1","op":"addSheet"}`})
	same(t, sends[29], []string{saveLine})
	next, longest := 0, 0
	var firsts []int
	for _, send := range sends[1:29] {
		if len(send) != 1 || !strings.HasPrefix(send[0], `{"columns":[{"type":"number"}],"op":"rows","sheet":"Sheet1","rows":[{"cells":[`) || !strings.HasSuffix(send[0], `]}]}`) {
			t.Fatalf("a send of %d lines, %.100s", len(send), send[0])
		}
		longest = max(longest, len(send[0]))
		firsts = append(firsts, next)
		_, rows, _ := strings.Cut(strings.TrimSuffix(send[0], "]}]}"), `{"cells":[`)
		for value := range strings.SplitSeq(rows, `]},{"cells":[`) {
			if value != strconv.Itoa(next) {
				t.Fatalf("the row %q is at %d", value, next)
			}
			next++
		}
	}
	same(t, firsts[:3], []int{0, 3916, 7767})
	same(t, []int{next, longest}, []int{100_000, 65_536})
}

func TestTheRowsAreSplitByTheLongestLineOfThePolicy(t *testing.T) {
	for name, tc := range map[string]struct {
		limit int
		want  [][]int
	}{
		"two rows are as long as the limit":              {62, [][]int{{1, 2}, {3, 4}, {5}}},
		"two rows are a byte longer":                     {61, [][]int{{1}, {2}, {3}, {4}, {5}}},
		"three rows are as long as the limit":            {76, [][]int{{1, 2, 3}, {4, 5}}},
		"no row fits, though the engine would refuse it": {40, [][]int{{1}, {2}, {3}, {4}, {5}}},
	} {
		want := [][]string{{createLine}}
		for _, values := range tc.want {
			want = append(want, []string{opOf("rows", values...)})
		}

		got := sendsOf(t, limited(tc.limit), func(s *WriteSession) error {
			return s.Rows("S", (&numbers{from: 1, count: 5}).rows, RowsOptions{})
		})

		t.Run(name, func(t *testing.T) { same(t, got, append(want, []string{saveLine})) })
	}
}

func TestALineIsAtMost64KiBWhateverThePolicyTakes(t *testing.T) {
	build := func(s *WriteSession) error {
		return s.Rows("S", (&numbers{count: 10_000}).rows, RowsOptions{})
	}
	plain := sendsOf(t, nil, build)
	same(t, sendsOf(t, limited(1_000_000), build), plain)
	same(t, len(plain), 5)
}

func TestEachOpLineHasTheNameAndTheColumnsOfItsCall(t *testing.T) {
	columns := RowsOptions{Columns: []Column{{Type: new("number"), Style: new("x")}, {}}}
	head := func(line string) string {
		return `{"columns":[{"style":"x","type":"number"},{}],` + strings.TrimPrefix(line, "{")
	}

	got := sendsOf(t, limited(120), do(
		func(s *WriteSession) error { return s.Rows("S", (&numbers{from: 1, count: 3}).rows, columns) },
		func(s *WriteSession) error {
			return s.AppendRows("S", (&numbers{from: 1, count: 7}).rows, RowsOptions{})
		},
		func(s *WriteSession) error {
			return s.ReplaceRows("S", (&numbers{from: 1, count: 6}).rows, RowsOptions{Columns: []Column{}})
		},
	))

	same(t, got, [][]string{
		{createLine},
		{head(opOf("rows", 1, 2))},
		{head(opOf("rows", 3))},
		{opOf("appendRows", 1, 2, 3, 4, 5)},
		{opOf("appendRows", 6, 7)},
		{`{"columns":[],` + opOf("replaceRows", 1, 2, 3, 4)[1:]},
		{`{"columns":[],` + opOf("replaceRows", 5, 6)[1:]},
		{saveLine},
	})
}

func TestARowThatAloneIsLongerThanTheLimitIsSentAlone(t *testing.T) {
	long := strings.Repeat("x", 100)
	alone := []string{`{"op":"rows","sheet":"S","rows":[{"cells":["` + long + `"]}]}`}

	got := sendsOf(t, limited(62), func(s *WriteSession) error {
		return s.Rows("S", RowsOf([]any{long}, []any{1}, []any{2}, []any{long}, []any{long}, []any{3}), RowsOptions{})
	})

	same(t, got, [][]string{{createLine}, alone, {opOf("rows", 1, 2)}, alone, alone, {opOf("rows", 3)}, {saveLine}})
}

func TestNoRowsAreOneOpAndARowMethodHoldsNoLine(t *testing.T) {
	got := sendsOf(t, nil, do(
		func(s *WriteSession) error { return s.Rows("S", RowsOf[WriteRow](), RowsOptions{}) },
		func(s *WriteSession) error { return s.DeleteSheet("S") },
		func(s *WriteSession) error { return s.Rows("S", (&numbers{count: 1}).rows, RowsOptions{}) },
	))

	same(t, got, [][]string{{createLine}, {opOf("rows")}, {`{"op":"deleteSheet","sheet":"S"}`}, {opOf("rows", 0)}, {saveLine}})
}

func TestStoppedSendsNothingWhileRowsAreRead(t *testing.T) {
	got := sendsOf(t, nil, func(s *WriteSession) error {
		return s.Rows("S", func(yield func(WriteRow, error) bool) {
			for i := range 3 {
				if s.Stopped() || !yield(WriteRow{Cells: []any{i}}, nil) || s.Stopped() {
					t.Error("stopped")
				}
			}
		}, RowsOptions{})
	})

	same(t, got, [][]string{{createLine}, {opOf("rows", 0, 1, 2)}, {saveLine}})
}

func TestARowIsWrittenByTheEnginesKeysAndItsCellsAsTheyAre(t *testing.T) {
	got := sent(t, func(s *WriteSession) error {
		return s.Rows("S", RowsOf(
			WriteRow{},
			WriteRow{Number: new(0), Height: new(0.0), Cells: []any{}},
			WriteRow{Number: new(7), Cells: []any{nil, "a\n", true, -1, uint8(2), 'a', 1.5, float32(0.1), 1e18}},
			WriteRow{Cells: []any{int(7), int8(7), int16(7), int32(7), int64(7), uint(7), uint8(7), uint16(7), uint32(7), uint64(7), float32(7), float64(7)}},
			WriteRow{Height: new(12.75), Cells: []any{
				Text("007"), Date{2024, 1, 31}, TimeOfDay{Hour: 8}, time.Date(2024, 1, 31, 8, 30, 0, 0, time.UTC), time.Minute, CellError{"#N/A"},
				Cell{Value: 1, Style: "x"}, Cell{Value: Text("a"), Style: ""}, Cell{Style: "x"}, Cell{},
				Formula{Text: "A1"}, Formula{Text: "A1", Result: 1, Array: new("A1:A2"), Style: new("x")},
				map[string]any{"number": 1, "style": nil}, map[string]any{},
			}},
		), RowsOptions{})
	})

	same(t, got, []string{`{"op":"rows","sheet":"S","rows":[` + strings.Join([]string{
		`{"cells":[]}`,
		`{"height":0,"row":0,"cells":[]}`,
		`{"row":7,"cells":[null,"a\u000a",true,-1,2,97,1.5,0.1,1e+18]}`,
		`{"cells":[7,7,7,7,7,7,7,7,7,7,7,7]}`,
		`{"height":12.75,"cells":[{"string":"007"},{"date":"2024-01-31"},{"time":"08:00:00.000"},{"datetime":"2024-01-31T08:30:00.000"},{"duration":"0:01:00.000"},{"error":"#N/A"},` +
			`{"style":"x","value":1},{"string":"a","style":""},{"style":"x"},{"style":""},` +
			`{"formula":"A1"},{"array":"A1:A2","formula":"A1","result":1,"style":"x"},` +
			`{"number":1,"style":null},{}]}`,
	}, ",") + `]}`})
}

// FuzzRowJSON writes any value of a cell to a row, which holds a plain value as
// it is and any other as the same keys as a `cell` op, or is an error where the
// op is one.
func FuzzRowJSON(f *testing.F) {
	addCellSeeds(f)
	f.Fuzz(func(t *testing.T, kind uint8, text string, whole int64, number float64) {
		value, want := fuzzedCell(kind, text, whole, number)
		if _, is := value.(map[string]any); is && want == nil && (text == "op" || text == "sheet" || text == "at") {
			// The op's own keys, which a row has none of.
			return
		}

		line, fault := appendRow(nil, WriteRow{Cells: []any{value, nil}})

		if (fault == nil) != (want != nil) {
			t.Fatalf("%#v: %s, error %v", value, line, fault)
		}
		if fault != nil {
			return
		}
		cell := any(want)
		if isPlain(value) {
			cell = want["value"]
		}
		if strings.ContainsAny(string(line), "\n\r") || !readsAs(line, map[string]any{"cells": []any{cell, nil}}) {
			t.Fatalf("%#v: %q is not one line that reads as %v", value, line, cell)
		}
	})
}

func TestNoRowIsSentOnceAnOpOfTheIteratorWasNotTaken(t *testing.T) {
	for name, more := range map[string]bool{"at the end of the rows": false, "before another row": true} {
		got := recorded(t, func(s *WriteSession) error {
			return s.Rows("S", func(yield func(WriteRow, error) bool) {
				if !yield(WriteRow{Cells: []any{1}}, nil) {
					t.Error("the first row was not taken")
				}
				_ = s.Cell("S", "A9", 1, CellOptions{})
				if more && yield(WriteRow{Cells: []any{strings.Repeat("x", chunkBytes)}}, nil) {
					t.Error("the second row was taken")
				}
			}, RowsOptions{})
		})
		t.Run(name, func(t *testing.T) { same(t, got, createLine+"\n~") })
	}
}

func TestTheItemOfAStopIsReadOfThePointerToARow(t *testing.T) {
	for pointer, want := range map[any]*int{
		"/rows/0": new(100), "/rows/12": new(112), "/rows/3/cells/7": new(103),
		"/rows": nil, "/rows/": nil, "/rows/x": nil, "/rows/-1": nil, "/rows/+1": nil, "/columns/1/type": nil, "/sheet": nil, "": nil, "3/cells": nil, 3.0: nil, nil: nil,
	} {
		if got := itemOf(Diagnostic{Location: map[string]any{"pointer": pointer}}, 100); !reflect.DeepEqual(got, want) {
			t.Errorf("%v: got %s", pointer, shown(got))
		}
	}
}
