package xlsxgraft

import (
	"context"
	"encoding/json"
	"math"
	"path/filepath"
	"reflect"
	"regexp"
	"strconv"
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

func TestACellValueIsReadBackAsItWasWrittenByCellAndInARowToAnAddedSheetAndToOneTheWorkbookHad(t *testing.T) {
	tokyo := time.FixedZone("UTC+9", 9*60*60)
	at := time.Date(2024, 1, 31, 8, 30, 0, 123_999_999, tokyo)
	had := filepath.Join(t.TempDir(), "had.xlsx")
	writer := engineWriter(t, nil)
	written(t, createTo(writer, had, WriteCreateOptions{}), ops(addSheet("A"), rowsOp("A", "old")))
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
		"a float of 16 digits":    {9508.400000000001, 9508.400000000001, ""},
		"a float of 17 digits":    {230096.33333333334, 230096.33333333334, ""},
		"a float below 1":         {0.36239870041058203, 0.36239870041058203, ""},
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
		"a Cell of a string":      {Cell{Value: "a", Style: "s"}, "a", ""},
		"a Cell of a bool":        {Cell{Value: true, Style: "s"}, true, ""},
		"a Cell of a TimeOfDay":   {Cell{Value: TimeOfDay{Hour: 8}, Style: "s"}, TimeOfDay{Hour: 8}, "hh:mm:ss"},
		"a Cell of a time":        {Cell{Value: at, Style: "s"}, time.Date(2024, 1, 31, 8, 30, 0, 123_000_000, tokyo), "yyyy-mm-dd hh:mm:ss"},
		"a Cell of a duration":    {Cell{Value: 36 * time.Hour, Style: "s"}, 36 * time.Hour, "[h]:mm:ss"},
		"a Cell of an error":      {Cell{Value: CellError{"#N/A"}, Style: "s"}, CellError{"#N/A"}, ""},
		"a Formula":               {Formula{Text: "SUM(1,2)", Result: 3, Array: new("A1:A2"), Style: new("s")}, 3.0, ""},
		"a Formula of a string":   {Formula{Text: `"a"&"b"`, Result: "ab"}, "ab", ""},
		"a Formula of false":      {Formula{Text: "1=2", Result: false}, false, ""},
		"a map":                   {map[string]any{"string": "007", "style": "s"}, "007", ""},
		"a map of a number":       {map[string]any{"number": 7}, 7.0, ""},
	} {
		format, options := StyleFormat{Font: map[string]any{"bold": true}}, CellOptions{}
		if tc.format != "" {
			format.NumberFormat = &tc.format
			if _, styled := tc.value.(Cell); !styled {
				options.Style = new("s")
			}
		}
		write := do(
			func(s *WriteSession) error { return s.Style("s", format) },
			func(s *WriteSession) error { return s.Cell("A", "A1", tc.value, options) },
		)
		inRow := tc.value
		if options.Style != nil {
			inRow = Cell{Value: tc.value, Style: "s"}
		}
		rows := RowsOf([]any{inRow})
		path := filepath.Join(t.TempDir(), "out.xlsx")
		for place, run := range map[string]func() Result[*WriteOutput]{
			"added": func() Result[*WriteOutput] {
				return written(t, createTo(writer, path, WriteCreateOptions{}), do(
					func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
					write,
				))
			},
			"had": func() Result[*WriteOutput] { return opened(t, had, path, write) },
			"added, in a row": func() Result[*WriteOutput] {
				return written(t, createTo(writer, path, WriteCreateOptions{}), do(
					func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
					func(s *WriteSession) error { return s.Style("s", format) },
					func(s *WriteSession) error { return s.Rows("A", rows, RowsOptions{}) },
				))
			},
			"had, in a row": func() Result[*WriteOutput] {
				return opened(t, had, path, do(
					func(s *WriteSession) error { return s.Style("s", format) },
					func(s *WriteSession) error { return s.ReplaceRows("A", rows, RowsOptions{}) },
				))
			},
		} {
			t.Run(name+" on a sheet "+place, func(t *testing.T) {
				result := run()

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
}

// opened is what a session of build that edits the workbook at in comes to,
// written to out.
func opened(t *testing.T, in, out string, build func(*WriteSession) error) Result[*WriteOutput] {
	t.Helper()
	return written(t, func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
		return engineWriter(t, nil).Open(context.Background(), in, out, WriteOpenOptions{}, build)
	}, build)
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

// formatOf is the attribute s of the cell at of the sheet A of the workbook at
// path, which must be an empty one, and the numFmtId of that cell format.
func formatOf(t *testing.T, path, at string) string {
	t.Helper()
	cell := between(entry(t, path, sheetPath(t, path, "A")), "", `<c r="`+at+`"`, ">")
	if !strings.HasSuffix(cell, "/") {
		t.Fatalf("%s is no empty cell: <c%s>", at, cell)
	}
	index, err := strconv.Atoi(between(cell, "", ` s="`, `"`))
	if err != nil {
		t.Fatalf("%s has no format: <c%s>", at, cell)
	}
	formats := between(entry(t, path, "xl/styles.xml"), "<cellXfs", ">", "</cellXfs>")
	return between(strings.Split(formats, "<xf ")[index+1], "", `numFmtId="`, `"`)
}

func TestNilWithAStyleIsAnEmptyCellOfThatFormatOnAnAddedSheetAndOneTheWorkbookHad(t *testing.T) {
	dir := t.TempDir()
	had, out := filepath.Join(dir, "had.xlsx"), filepath.Join(dir, "out.xlsx")
	writer := engineWriter(t, nil)
	written(t, createTo(writer, had, WriteCreateOptions{}), ops(addSheet("A"), rowsOp("A", "a", "b")))
	write := do(
		// The number format 2 of ECMA-376.
		func(s *WriteSession) error { return s.Style("s", StyleFormat{NumberFormat: new("0.00")}) },
		func(s *WriteSession) error { return s.Cell("A", "A1", nil, CellOptions{Style: new("s")}) },
	)

	added := written(t, createTo(writer, out, WriteCreateOptions{}), do(
		func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
		write,
	))

	if !added.Success {
		t.Fatalf("result = %s", shown(added))
	}
	same(t, contents(t, out), []string{"A: 1[<nil>]"})
	same(t, formatOf(t, out, "A1"), "2")

	edited := opened(t, had, out, write)

	if !edited.Success {
		t.Fatalf("result = %s", shown(edited))
	}
	same(t, contents(t, out), []string{"A: 1[<nil> b]"})
	same(t, formatOf(t, out, "A1"), "2")
}

func TestACellWithANilValueInARowIsAnEmptyCellOfThatFormatAndANilWritesNone(t *testing.T) {
	dir := t.TempDir()
	had, out := filepath.Join(dir, "had.xlsx"), filepath.Join(dir, "out.xlsx")
	writer := engineWriter(t, nil)
	written(t, createTo(writer, had, WriteCreateOptions{}), ops(addSheet("A"), rowsOp("A", "a", "b")))
	style := func(s *WriteSession) error { return s.Style("s", StyleFormat{NumberFormat: new("0.00")}) }
	rows := RowsOf([]any{Cell{Style: "s"}, nil, 1})

	for name, result := range map[string]Result[*WriteOutput]{
		"added.xlsx": written(t, createTo(writer, filepath.Join(dir, "added.xlsx"), WriteCreateOptions{}), do(
			func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
			style,
			func(s *WriteSession) error { return s.Rows("A", rows, RowsOptions{}) },
		)),
		"out.xlsx": opened(t, had, out, do(
			style,
			func(s *WriteSession) error { return s.ReplaceRows("A", rows, RowsOptions{}) },
		)),
	} {
		path := filepath.Join(dir, name)
		if !result.Success {
			t.Fatalf("%s: result = %s", name, shown(result))
		}
		same(t, contents(t, path), []string{"A: 1[<nil> <nil> 1]"})
		same(t, formatOf(t, path, "A1"), "2")
		if sheet := entry(t, path, sheetPath(t, path, "A")); strings.Contains(sheet, `r="B1"`) {
			t.Errorf("%s: the nil is a cell: %s", name, sheet)
		}
	}
}

func TestTheEngineRefusesAValueForACellThatATableOrAFormulaTheWorkbookHadOwns(t *testing.T) {
	owned := writeWorkbook(t, worksheet("A",
		`<row r="1"><c r="A1"><f t="shared" ref="A1:A3" si="0">1+1</f><v>2</v></c><c r="C1"><v>1</v></c><c r="D1"><v>1</v></c></row>`+
			`<row r="2"><c r="A2"><f t="shared" si="0"/><v>2</v></c><c r="C2"><v>1</v></c><c r="D2"><f t="dataTable" ref="D2:D3" dt2D="0" dtr="0" r1="C1"/><v>1</v></c></row>`+
			`<row r="3"><c r="A3"><f t="shared" si="0"/><v>2</v></c><c r="C3"><v>2</v></c><c r="D3"><v>1</v></c></row>`))
	const table, array = "../../fixtures/table.xlsx", "../../fixtures/dynamic-array.xlsx"
	for name, tc := range map[string]struct {
		in, sheet, at string
		// reason is why a value is refused, "" when it is taken.
		reason string
	}{
		"a header cell of a table":               {table, "Data", "B1", "table_header"},
		"a cell below it":                        {table, "Data", "B2", ""},
		"the first cell of a shared formula":     {owned, "A", "A1", "cell_in_formula"},
		"another cell of it":                     {owned, "A", "A2", ""},
		"the top-left cell of an array formula":  {array, "Sheet1", "A1", ""},
		"another cell of the array formula":      {array, "Sheet1", "A2", "cell_in_formula"},
		"the first cell of a data table":         {owned, "A", "D2", "cell_in_formula"},
		"another cell of a data table":           {owned, "A", "D3", "cell_in_formula"},
		"a cell beside the ones a formula takes": {owned, "A", "C2", ""},
	} {
		for _, value := range []any{7, nil, Formula{Text: "1+1"}} {
			result := opened(t, tc.in, filepath.Join(t.TempDir(), "out.xlsx"), func(s *WriteSession) error {
				return s.Cell(tc.sheet, tc.at, value, CellOptions{})
			})

			if tc.reason == "" {
				if !result.Success {
					t.Errorf("%v in %s: result = %s", value, name, shown(result))
				}
				continue
			}
			if result.Success || len(result.Diagnostics) != 1 || result.Diagnostics[0].Args["reason"] != tc.reason {
				t.Errorf("%v in %s: result = %s", value, name, shown(result))
			}
		}
	}
}

func TestTheEngineTakesAValueInsideAnArrayFormulaTheSessionWrote(t *testing.T) {
	dir := t.TempDir()
	had, out := filepath.Join(dir, "had.xlsx"), filepath.Join(dir, "out.xlsx")
	writer := engineWriter(t, nil)
	written(t, createTo(writer, had, WriteCreateOptions{}), ops(addSheet("A"), rowsOp("A", "a")))
	write := do(
		func(s *WriteSession) error {
			return s.Cell("A", "A1", Formula{Text: "SEQUENCE(2)", Result: 1, Array: new("A1:A2")}, CellOptions{})
		},
		func(s *WriteSession) error { return s.Cell("A", "A2", 7, CellOptions{}) },
	)

	for name, result := range map[string]Result[*WriteOutput]{
		"a sheet the workbook had": opened(t, had, out, write),
		"an added sheet": written(t, createBytes(writer, WriteCreateOptions{}), do(
			func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
			write,
		)),
	} {
		if !result.Success {
			t.Errorf("%s: result = %s", name, shown(result))
		}
	}
	same(t, contents(t, out), []string{"A: 1[1] 2[7]"})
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

func TestAValueNoCellTakesIsAnErrorThatNamesTheCallAndTheCell(t *testing.T) {
	plain := CellOptions{}
	styled := CellOptions{Style: new("x")}
	twice := "the style is given by the value and by CellOptions: give it once"
	formatAlone := "a Cell with a nil Value is a format alone, which a row takes and Cell does not: StyleCell writes one"
	date := " is no day from 0001-01-01 to 9999-12-31"
	clock := " is no time of day: Hour is 0 to 23, Minute and Second are 0 to 59, and Millisecond is 0 to 999"
	for _, tc := range []struct {
		value   any
		options CellOptions
		want    string
	}{
		{decimal{"1.5"}, plain, "a xlsxgraft.decimal" + noCellValue},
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
		{Cell{}, plain, formatAlone},
		{Cell{Style: "x"}, plain, formatAlone},
		{Cell{Value: Cell{Value: 1}}, plain, "a Cell in a Cell: give one, with one Style"},
		{Cell{Value: Formula{Text: "A1"}}, plain, "a Formula in a Cell: give the Formula alone, with its Style"},
		{Cell{Value: map[string]any{"string": "a"}}, plain, "a map in a Cell: give the map alone, with its key `style`"},
		{Cell{Value: decimal{}, Style: "x"}, plain, "a xlsxgraft.decimal" + noCellValue},
		{Cell{Value: 1, Style: "\xff"}, plain, "style: a string that is not UTF-8"},
		{Formula{Result: 1}, plain, "a Formula with no Text"},
		{Formula{Text: " "}, plain, "a Formula with no Text"},
		{Formula{Text: "\n\t\u3000 "}, plain, "a Formula with no Text"},
		{Formula{Text: "\xff"}, plain, "formula: a string that is not UTF-8"},
		{Formula{Text: "A1", Result: math.Inf(1)}, plain, "result: +Inf is not a number JSON has"},
		{map[string]any(nil), plain, "a nil map is no cell value"},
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

	want := `^xlsxgraft: call 0: Cell\("s{200}\.\.\.", "a{200}\.\.\."\): a .{200}\.\.\. is no cell value: WriteSession\.Cell lists the types of one, and a value of another type is not converted$`
	if got == nil || !regexp.MustCompile(want).MatchString(got.Error()) {
		t.Errorf("error = %v", got)
	}
}
