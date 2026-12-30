package xlsxgraft

import (
	"context"
	"encoding/json"
	"math"
	"path/filepath"
	"reflect"
	"regexp"
	"strings"
	"testing"
	"time"
)

// The values of [WriteSession.Cell]: written by the real CLI and read back,
// and the errors of those no cell takes.

// readBackValues are the values of the first row of the first sheet of the
// workbook at path, its date-times in loc.
func readBackValues(t *testing.T, path string, loc *time.Location) []any {
	t.Helper()
	result, err := Open(context.Background(), path, func(book *Book) ([]any, error) {
		rows := book.SheetAt(0).Rows()
		defer rows.Close()
		if !rows.Next() {
			return nil, rows.Err()
		}
		return rows.Row().Values, nil
	}, WithCLI(engineCLI(t)), WithLocation(loc))
	if err != nil || !result.Success {
		t.Fatalf("reading %s: %+v, %v", path, result, err)
	}
	return result.Value
}

func TestACellValueIsReadBackAsItWasWritten(t *testing.T) {
	tokyo := time.FixedZone("UTC+9", 9*60*60)
	at := time.Date(2024, 1, 31, 8, 30, 0, 123_999_999, tokyo)
	for name, tc := range map[string]struct {
		value, want any
		// format is the number format of the cell, "" for one without a style
		// unless value has one. The reader tells a date from a number by it.
		format string
	}{
		"a string":                {"a/é \"\n", "a/é \"\n", ""},
		"an empty string":         {"", "", ""},
		"a string like a number":  {"007", "007", ""},
		"a bool":                  {true, true, ""},
		"false":                   {false, false, ""},
		"an int":                  {-3, -3.0, ""},
		"a rune":                  {'a', 97.0, ""},
		"a uint8":                 {uint8(255), 255.0, ""},
		"the largest integer":     {int64(1 << 53), float64(1 << 53), ""},
		"a float":                 {0.1, 0.1, ""},
		"a float32":               {float32(0.5), 0.5, ""},
		"a float past 2^53":       {1e18, 1e18, ""},
		"Text":                    {Text("2024-01-31"), "2024-01-31", ""},
		"a date":                  {Date{2024, time.January, 31}, Date{2024, time.January, 31}, "yyyy-mm-dd"},
		"the first day":           {Date{1900, time.January, 1}, Date{1900, time.January, 1}, "yyyy-mm-dd"},
		"the day before":          {Date{1899, time.December, 31}, nil, "yyyy-mm-dd"},
		"the year 1":              {Date{1, time.January, 1}, nil, "yyyy-mm-dd"},
		"no time":                 {time.Time{}, nil, "yyyy-mm-dd"},
		"the last day":            {Date{9999, time.December, 31}, Date{9999, time.December, 31}, "yyyy-mm-dd"},
		"a leap day":              {Date{2024, time.February, 29}, Date{2024, time.February, 29}, "yyyy-mm-dd"},
		"midnight":                {TimeOfDay{}, TimeOfDay{}, "hh:mm:ss"},
		"the end of a day":        {TimeOfDay{23, 59, 59, 999}, TimeOfDay{23, 59, 59, 999}, "hh:mm:ss"},
		"a time":                  {at, time.Date(2024, 1, 31, 8, 30, 0, 123_000_000, tokyo), "yyyy-mm-dd hh:mm:ss"},
		"a duration":              {36*time.Hour + 15*time.Minute + 1500*time.Millisecond + 999*time.Microsecond, 36*time.Hour + 15*time.Minute + 1500*time.Millisecond, "[h]:mm:ss"},
		"less than a millisecond": {-999 * time.Microsecond, time.Duration(0), "[h]:mm:ss"},
		"an error value":          {CellError{"#N/A"}, CellError{"#N/A"}, ""},
		"a Cell":                  {Cell{Value: 5, Style: "s"}, 5.0, ""},
		"a Cell of a Date":        {Cell{Value: Date{2024, time.May, 6}, Style: "s"}, Date{2024, time.May, 6}, "yyyy-mm-dd"},
		"a Cell of Text":          {Cell{Value: Text("007"), Style: "s"}, "007", ""},
		"a Formula":               {Formula{Text: "SUM(1,2)", Result: 3, Array: new("A1:A2"), Style: new("s")}, 3.0, ""},
		"a Formula of a string":   {Formula{Text: `"a"&"b"`, Result: "ab"}, "ab", ""},
		"a Formula of false":      {Formula{Text: "1=2", Result: false}, false, ""},
		"a map":                   {map[string]any{"string": "007", "style": "s"}, "007", ""},
		"a map of a number":       {map[string]any{"number": 7}, 7.0, ""},
	} {
		t.Run(name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "out.xlsx")
			format, options := StyleFormat{Font: map[string]any{"bold": true}}, CellOptions{}
			if tc.format != "" {
				format.NumberFormat = &tc.format
				if _, styled := tc.value.(Cell); !styled {
					options.Style = new("s")
				}
			}

			result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), do(
				func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
				func(s *WriteSession) error { return s.Style("s", format) },
				func(s *WriteSession) error { return s.Cell("A", "A1", tc.value, options) },
			))

			if tc.want == nil {
				// The engine's to refuse: it is before the workbook's first day.
				if result.Success || len(result.Diagnostics) != 1 || result.Diagnostics[0].Args["reason"] != "date_out_of_range" {
					t.Errorf("result = %s", shown(result))
				}
				return
			}
			if !result.Success {
				t.Fatalf("result = %s", shown(result))
			}
			got := readBackValues(t, path, tokyo)
			if len(got) != 1 || !reflect.DeepEqual(got[0], tc.want) && !sameInstant(got[0], tc.want) {
				t.Errorf("read %#v, want %#v", got, tc.want)
			}
		})
	}
}

func TestAStringPastTheMostACellHoldsIsCutAndSaved(t *testing.T) {
	most := strings.Repeat("a", 32767)
	for name, value := range map[string]any{
		"a string":                most + "bc",
		"Text":                    Text(most + "b"),
		"a Cell":                  Cell{Value: most + "b", Style: "s"},
		"the Result":              Formula{Text: "A2", Result: most + "b"},
		"of UTF-16, not of runes": most[:32766] + "\U0001F600",
	} {
		t.Run(name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "out.xlsx")
			build := do(
				func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
				func(s *WriteSession) error { return s.Style("s", StyleFormat{Font: map[string]any{"bold": true}}) },
				func(s *WriteSession) error { return s.Cell("A", "A1", value, CellOptions{}) },
			)
			want := most
			if name == "of UTF-16, not of runes" {
				want = most[:32766]
			}

			result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), build)

			if !result.Success || len(result.Diagnostics) != 1 || result.Diagnostics[0].Code != "cell_truncated" || result.Diagnostics[0].Severity != "warn" {
				t.Fatalf("result = %s", shown(result))
			}
			if got := readBackValues(t, path, time.UTC); len(got) != 1 || got[0] != want {
				t.Errorf("read a value of another length than %d", len(want))
			}

			strict := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{Rules: VerifyRules{FailOn: "warn"}}), build)

			if strict.Success || strict.Value.Workbook != nil || len(strict.Diagnostics) != 1 || strict.Diagnostics[0].Code != "cell_truncated" {
				t.Errorf("with FailOn: %s", shown(strict))
			}
		})
	}
}

// sameInstant is whether both are the same time.Time.
func sameInstant(got, want any) bool {
	a, isTime := got.(time.Time)
	b, isTimeToo := want.(time.Time)
	return isTime && isTimeToo && a.Equal(b)
}

func TestNilEmptiesACellAndAStyleAloneKeepsItsValue(t *testing.T) {
	path := filepath.Join(t.TempDir(), "book.xlsx")
	writer := engineWriter(t, nil)
	written(t, createTo(writer, path, WriteCreateOptions{}), ops(addSheet("A"), rowsOp("A", "a", "b", "c")))
	bold := func(s *WriteSession) error {
		return s.Style("s", StyleFormat{Font: map[string]any{"bold": true}})
	}

	result, err := writer.Open(context.Background(), path, path, WriteOpenOptions{}, do(
		bold,
		func(s *WriteSession) error { return s.Cell("A", "A1", nil, CellOptions{}) },
		func(s *WriteSession) error { return s.Cell("A", "B1", nil, CellOptions{Style: new("s")}) },
		func(s *WriteSession) error { return s.StyleCell("A", "C1", "s", StyleCellOptions{}) },
	))
	if err != nil || !result.Success {
		t.Fatalf("result %s, error %v", shown(result), err)
	}
	same(t, contents(t, path), []string{"A: 1[<nil> <nil> c]"})

	added := written(t, createBytes(writer, WriteCreateOptions{}), do(
		func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
		func(s *WriteSession) error { return s.Cell("A", "A1", nil, CellOptions{}) },
	))
	if added.Success || added.Diagnostics[0].Args["reason"] != "required" {
		t.Errorf("result = %s", shown(added))
	}
}

func TestTheEngineRefusesWhatAValueOfATypeItTakesHolds(t *testing.T) {
	for name, tc := range map[string]struct {
		value  any
		reason string
	}{
		"an integer past 2^53": {int64(1<<53 + 1), "inexact_integer"},
		"a negative duration":  {-time.Second, "value_text_invalid"},
		"an unknown error":     {CellError{"#NO"}, "value_text_invalid"},
		"a map of two tags":    {map[string]any{"string": "a", "number": 1}, "tags_too_many"},
		"a map of a key":       {map[string]any{"String": "a"}, "unknown_key"},
		"an empty map":         {map[string]any{}, "required"},
	} {
		result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), do(
			func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
			func(s *WriteSession) error { return s.Cell("A", "A1", tc.value, CellOptions{}) },
		))
		if result.Success || len(result.Diagnostics) != 1 || result.Diagnostics[0].Args["reason"] != tc.reason || !reflect.DeepEqual(result.Value.Stop, &WriteOutputStop{Call: 1}) {
			t.Errorf("%s: result = %s", name, shown(result))
		}
	}
}

type decimal struct{ digits string }

type status string

type count int

type (
	flag   bool
	ratio  float32
	rate   float64
	port   uint16
	size   uint32
	mask   uint64
	octet  uint8
	octets []octet
	tagged map[string]any
	// timeout stands for a time.Duration, which its kind does not say.
	timeout time.Duration
)

// The integer is followed by the type it stands for: as an int64 alone a
// timeout would be saved as its nanoseconds.
const orTheType = ", or the type of this package or of time it stands for"

func TestTheValueAnErrorSaysToGiveIsTaken(t *testing.T) {
	digits, whole, text := json.Number("12.5"), json.Number("12"), "a"
	float, _ := digits.Float64()
	integer, _ := whole.Int64()
	result := "a string, a bool, an integer or a finite float"
	for _, tc := range []struct {
		value any
		give  string
		// followed are what a caller who does as give says gives, by the
		// line it is written as.
		followed map[string]any
	}{
		{digits, "its Int64 or its Float64, or Text(value) for its digits as text", map[string]any{
			`{"value":12.5}`: float, `{"value":12}`: integer, `{"string":"12.5"}`: Text(digits),
		}},
		{&text, "the value it points to, or nil when it is a nil pointer", map[string]any{`{"value":"a"}`: text, `{"value":null}`: nil}},
		{Cell{Value: &text, Style: "x"}, "the value it points to, or nil without the Cell when it is a nil pointer", map[string]any{
			`{"style":"x","value":"a"}`: Cell{Value: text, Style: "x"}, `{"value":null}`: nil,
		}},
		{[]byte("a"), "string(value)", map[string]any{`{"value":"a"}`: string([]byte("a"))}},
		{json.RawMessage("a"), "string(value)", map[string]any{`{"value":"a"}`: string(json.RawMessage("a"))}},
		{octets{'a'}, "string(value)", map[string]any{`{"value":"a"}`: string(octets{'a'})}},
		{[]any{1, "b"}, "one value for each cell", map[string]any{`{"value":1}`: 1, `{"value":"b"}`: "b"}},
		{tagged{"number": 1}, "a map[string]any", map[string]any{`{"number":1}`: map[string]any(tagged{"number": 1})}},
		{Cell{Value: tagged{"number": 1}, Style: "x"}, "a map[string]any without the Cell, with its key `style`", map[string]any{
			`{"number":1,"style":"x"}`: map[string]any{"number": 1, "style": "x"},
		}},
		{status("open"), "string(value)", map[string]any{`{"value":"open"}`: string(status("open"))}},
		{flag(true), "bool(value)", map[string]any{`{"value":true}`: bool(flag(true))}},
		{ratio(0.1), "float32(value)", map[string]any{`{"value":0.1}`: float32(ratio(0.1))}},
		{rate(0.1), "float64(value)", map[string]any{`{"value":0.1}`: float64(rate(0.1))}},
		{count(-3), "int64(value)" + orTheType, map[string]any{`{"value":-3}`: int64(count(-3))}},
		{timeout(time.Second), "int64(value)" + orTheType, map[string]any{`{"duration":"0:00:01.000"}`: time.Duration(timeout(time.Second))}},
		{time.May, "int64(value)" + orTheType, map[string]any{`{"value":5}`: int64(time.May)}},
		{octet(3), "uint64(value)" + orTheType, map[string]any{`{"value":3}`: uint64(octet(3))}},
		{port(3), "uint64(value)" + orTheType, map[string]any{`{"value":3}`: uint64(port(3))}},
		{size(3), "uint64(value)" + orTheType, map[string]any{`{"value":3}`: uint64(size(3))}},
		// An int64 of it would be -1.
		{mask(math.MaxUint64), "uint64(value)" + orTheType, map[string]any{`{"value":18446744073709551615}`: uint64(mask(math.MaxUint64))}},
		{decimal{"1.5"}, "a float64 or a string", map[string]any{`{"value":1.5}`: 1.5, `{"value":"1.5"}`: "1.5"}},
		{Formula{Text: "A1", Result: map[string]any{"number": 1}}, result, map[string]any{`{"formula":"A1","result":1}`: Formula{Text: "A1", Result: 1}}},
		{Formula{Text: "A1", Result: []any{1}}, result, map[string]any{`{"formula":"A1","result":1}`: Formula{Text: "A1", Result: 1}}},
		{Formula{Text: "A1", Result: time.Hour}, result, map[string]any{`{"formula":"A1","result":0.5}`: Formula{Text: "A1", Result: 0.5}}},
		{Formula{Text: "A1", Result: digits}, result, map[string]any{`{"formula":"A1","result":12.5}`: Formula{Text: "A1", Result: float}}},
		{Formula{Text: "A1", Result: &text}, result, map[string]any{`{"formula":"A1","result":"a"}`: Formula{Text: "A1", Result: text}}},
		{Formula{Text: "A1", Result: flag(true)}, result, map[string]any{`{"formula":"A1","result":true}`: Formula{Text: "A1", Result: true}}},
	} {
		_, fault := cellMembers(tc.value)
		if fault == nil || !strings.HasSuffix(fault.why, ": give "+tc.give) {
			t.Errorf("got  %v\nwant : give %s", fault, tc.give)
		}
		for want, value := range tc.followed {
			op, fault := cellOp("S", "A1", value, CellOptions{})
			if fault != nil {
				t.Errorf("%#v, given for %#v: %v", value, tc.value, fault)
				continue
			}
			for _, key := range []string{"op", "sheet", "at"} {
				delete(op, key)
			}
			if got, err := optionJSON(op); err != nil || string(got) != want {
				t.Errorf("got  %s, %v\nwant %s", got, err, want)
			}
		}
	}
}

func TestAValueNoCellTakesIsAnErrorThatSaysWhatToGive(t *testing.T) {
	plain := CellOptions{}
	styled := CellOptions{Style: new("x")}
	twice := "the style is given by the value and by CellOptions: give it once"
	date := " is no day from 0001-01-01 to 9999-12-31"
	clock := " is no time of day: Hour is 0 to 23, Minute and Second are 0 to 59, and Millisecond is 0 to 999"
	for _, tc := range []struct {
		value   any
		options CellOptions
		want    string
	}{
		{decimal{"1.5"}, plain, "a xlsxgraft.decimal is no cell value: give a float64 or a string"},
		{status("open"), plain, "a xlsxgraft.status is no cell value: give string(value)"},
		{count(3), plain, "a xlsxgraft.count is no cell value: give int64(value)" + orTheType},
		{new(3), plain, "a *int is no cell value: give the value it points to, or nil when it is a nil pointer"},
		{(*Cell)(nil), plain, "a *xlsxgraft.Cell is no cell value: give the value it points to, or nil when it is a nil pointer"},
		{[]byte("a"), plain, "a []uint8 is no cell value: give string(value)"},
		{[]any{1}, plain, "a []interface {} is no cell value: give one value for each cell"},
		{[2]int{}, plain, "a [2]int is no cell value: give one value for each cell"},
		{map[string]string{"string": "a"}, plain, "a map[string]string is no cell value: give a map[string]any"},
		{complex(1, 1), plain, "a complex128 is no cell value: give a float64 or a string"},
		{json.Number("1"), plain, "a json.Number is no cell value: give its Int64 or its Float64, or Text(value) for its digits as text"},
		{math.NaN(), plain, "value: NaN is not a number JSON has"},
		{float32(math.Inf(-1)), plain, "value: -Inf is not a number JSON has"},
		{"\xff", plain, "value: a string that is not UTF-8"},
		{Text("\xff"), plain, "string: a string that is not UTF-8"},
		{CellError{"\xff"}, plain, "error: a string that is not UTF-8"},
		{Date{}, plain, "the Date 0000-00-00" + date},
		{Date{0, 12, 31}, plain, "the Date 0000-12-31" + date},
		{Date{10000, 1, 1}, plain, "the Date 10000-01-01" + date},
		{Date{2023, 2, 29}, plain, "the Date 2023-02-29" + date},
		{Date{2024, 13, 1}, plain, "the Date 2024-13-01" + date},
		{Date{2024, 1, 0}, plain, "the Date 2024-01-00" + date},
		// A day so far past its month that it is one of the same month again.
		{Date{2024, 1, 367}, plain, "the Date 2024-01-367" + date},
		{TimeOfDay{Hour: 24}, plain, "the TimeOfDay 24:00:00.000" + clock},
		{TimeOfDay{Minute: 60}, plain, "the TimeOfDay 00:60:00.000" + clock},
		{TimeOfDay{Second: 60}, plain, "the TimeOfDay 00:00:60.000" + clock},
		{TimeOfDay{Millisecond: 1000}, plain, "the TimeOfDay 00:00:00.1000" + clock},
		{TimeOfDay{Hour: -1}, plain, "the TimeOfDay -1:00:00.000" + clock},
		{TimeOfDay{Minute: -1}, plain, "the TimeOfDay 00:-1:00.000" + clock},
		{TimeOfDay{Second: -1}, plain, "the TimeOfDay 00:00:-1.000" + clock},
		{TimeOfDay{Millisecond: -1}, plain, "the TimeOfDay 00:00:00.-01" + clock},
		// Year 1 in UTC, and the year before in its own location.
		{time.Date(1, 1, 1, 0, 0, 0, 0, time.UTC).In(time.FixedZone("", -3600)), plain, "the time.Time is in the year 0 of its location, which is not from 1 to 9999"},
		{time.Date(9999, 12, 31, 23, 30, 0, 0, time.UTC).In(time.FixedZone("", 3600)), plain, "the time.Time is in the year 10000 of its location, which is not from 1 to 9999"},
		{Cell{}, plain, "a Cell with a nil Value: StyleCell writes a style and keeps the value, and nil empties the cell"},
		{Cell{Style: "x"}, plain, "a Cell with a nil Value: StyleCell writes a style and keeps the value, and nil empties the cell"},
		{Cell{Value: Cell{Value: 1}}, plain, "a Cell in a Cell: give one, with one Style"},
		{Cell{Value: Formula{Text: "A1"}}, plain, "a Formula in a Cell: give the Formula alone, with its Style"},
		{Cell{Value: map[string]any{"string": "a"}}, plain, "a map in a Cell: give the map alone, with its key `style`"},
		{Cell{Value: decimal{}, Style: "x"}, plain, "a xlsxgraft.decimal is no cell value: give a float64 or a string"},
		{Cell{Value: 1, Style: "\xff"}, plain, "style: a string that is not UTF-8"},
		{Formula{Result: 1}, plain, "a Formula with no Text"},
		{Formula{Text: " "}, plain, "a Formula with no Text"},
		{Formula{Text: "\n\t\u3000 "}, plain, "a Formula with no Text"},
		{Formula{Text: "\xff"}, plain, "formula: a string that is not UTF-8"},
		{Formula{Text: "A1", Result: Date{2024, 1, 31}}, plain, "a xlsxgraft.Date is no Result of a Formula: give a string, a bool, an integer or a finite float"},
		{Formula{Text: "A1", Result: Text("a")}, plain, "a xlsxgraft.Text is no Result of a Formula: give a string, a bool, an integer or a finite float"},
		{Formula{Text: "A1", Result: math.Inf(1)}, plain, "result: +Inf is not a number JSON has"},
		{map[string]any(nil), plain, "a nil map is no cell value: give nil"},
		{map[string]any{"string": "a", "op": "cell"}, plain, "the map has the key `op`, which Cell sets itself"},
		{map[string]any{"string": "a", "sheet": nil}, plain, "the map has the key `sheet`, which Cell sets itself"},
		{map[string]any{"string": "a", "at": "B2"}, plain, "the map has the key `at`, which Cell sets itself"},
		{map[string]any{"number": json.Number("1")}, plain, "number: the type json.Number is not written as JSON: give nil, a string, a bool, an integer, a finite float, a map[string]any or a []any"},
		{Cell{Value: 1}, styled, twice},
		{Cell{Value: 1, Style: "x"}, CellOptions{Style: new("")}, twice},
		{Formula{Text: "A1", Style: new("")}, styled, twice},
		{map[string]any{"style": nil}, styled, twice},
	} {
		var first error
		result, err := createBytes(engineWriter(t, nil), WriteCreateOptions{})(func(session *WriteSession) error {
			first = session.Cell("Sales", "B2", tc.value, tc.options)
			return nil
		})

		if want := `xlsxgraft: call 0: Cell("Sales", "B2"): ` + tc.want; first == nil || first.Error() != want {
			t.Errorf("got  %v\nwant %s", first, want)
		}
		if first == nil || err != first {
			t.Errorf("%s: the session returned %v", tc.want, err)
		}
		same(t, result, Result[*WriteOutput]{})
	}
}

func TestACellOfAStoppedSessionIsNotLookedAtAndAfterBuildItIsClosed(t *testing.T) {
	var late, closed error
	var kept *WriteSession
	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), func(session *WriteSession) error {
		kept = session
		if err := session.AddSheet("", AddSheetOptions{}); err != nil || !session.Stopped() {
			t.Errorf("error %v, or not stopped", err)
		}
		late = session.Cell("A", "A1", decimal{}, CellOptions{})
		return nil
	})
	closed = kept.Cell("A", "A1", decimal{}, CellOptions{})

	same(t, late, error(nil))
	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 0}})
	same(t, result.Diagnostics[0].Code, "op_refused")
	if closed != ErrSessionClosed {
		t.Errorf("a cell after build = %v", closed)
	}
}

func TestALongTypeOrTextIsCutInTheMessage(t *testing.T) {
	var got error
	_, _ = createBytes(engineWriter(t, nil), WriteCreateOptions{})(func(session *WriteSession) error {
		got = session.Cell(strings.Repeat("s", 201), strings.Repeat("a", 201), struct {
			AFieldWithALongNameSoThatTheTypeIsLongerThanWhatAMessageQuotes1 int
			AFieldWithALongNameSoThatTheTypeIsLongerThanWhatAMessageQuotes2 int
			AFieldWithALongNameSoThatTheTypeIsLongerThanWhatAMessageQuotes3 int
		}{}, CellOptions{})
		return nil
	})

	want := `^xlsxgraft: call 0: Cell\("s{200}\.\.\.", "a{200}\.\.\."\): a .{200}\.\.\. is no cell value: give a float64 or a string$`
	if got == nil || !regexp.MustCompile(want).MatchString(got.Error()) {
		t.Errorf("error = %v", got)
	}
}
