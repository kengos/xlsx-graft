package xlsxgraft

import (
	"encoding/json"
	"errors"
	"fmt"
	"math/big"
	"net"
	"testing"
	"time"
)

// The types a cell takes, and those it does not: a value is judged by its
// dynamic type alone, in the `cell` op, in a row, and as the Value of a [Cell] in
// either.

type decimal struct{ digits string }

// Types of the caller's own, each made of one that a cell takes.
type (
	status  string
	flag    bool
	count   int
	mask    uint64
	rate    float64
	timeout time.Duration
	stamp   time.Time
	birth   Date
	mishap  CellError
	tagged  map[string]any
)

// noCellValue follows the type that no cell takes.
const noCellValue = " is no cell value: WriteSession.Cell lists the types of one, and a value of another type is not converted"

// untaken are values of each type that no cell takes, by how an error names it.
var untaken = map[string][]any{
	"xlsxgraft.decimal":   {decimal{}, decimal{"1.5"}},
	"*xlsxgraft.decimal":  {(*decimal)(nil), &decimal{"1.5"}},
	"xlsxgraft.status":    {status(""), status("open")},
	"xlsxgraft.flag":      {flag(false), flag(true)},
	"xlsxgraft.count":     {count(0), count(-3)},
	"xlsxgraft.mask":      {mask(0), mask(3)},
	"xlsxgraft.rate":      {rate(0), rate(0.1)},
	"xlsxgraft.timeout":   {timeout(0), timeout(time.Second)},
	"xlsxgraft.stamp":     {stamp{}, stamp(time.Now())},
	"xlsxgraft.birth":     {birth{}, birth{2024, 1, 31}},
	"xlsxgraft.mishap":    {mishap{}, mishap{"#N/A"}},
	"xlsxgraft.tagged":    {tagged(nil), tagged{"number": 1}},
	"time.Month":          {time.May},
	"json.Number":         {json.Number(""), json.Number("12.5")},
	"*int":                {(*int)(nil), new(3)},
	"*string":             {(*string)(nil), new("a")},
	"*time.Time":          {(*time.Time)(nil), new(time.Now())},
	"*xlsxgraft.Cell":     {(*Cell)(nil), &Cell{Value: 1, Style: "x"}},
	"*big.Int":            {(*big.Int)(nil), big.NewInt(3)},
	"*errors.errorString": {errors.New("#N/A")},
	"[]uint8":             {[]byte(nil), []byte{}, []byte("a")},
	// Another package's type under this name since Go 1.27: jsontext.Value.
	fmt.Sprintf("%T", json.RawMessage(nil)): {json.RawMessage(nil), json.RawMessage("1")},
	"net.IP":                                {net.IP(nil), net.IPv4(127, 0, 0, 1)},
	"[16]uint8":                             {[16]byte{}},
	"[]interface {}":                        {[]any(nil), []any{1, "b"}},
	"[]string":                              {[]string(nil), []string{"a"}},
	"map[string]string":                     {map[string]string(nil), map[string]string{"string": "a"}},
	"uintptr":                               {uintptr(1)},
	"complex128":                            {complex(1, 1)},
	"func()":                                {(func())(nil), func() {}},
	"chan int":                              {(chan int)(nil), make(chan int)},
}

// cellFaults are the error of value in each place a cell value is given.
func cellFaults(value any) map[string]*jsonFault {
	_, op := cellOp("S", "A1", value, CellOptions{})
	_, styled := cellOp("S", "A1", Cell{Value: value, Style: "x"}, CellOptions{})
	_, row := appendRow(nil, WriteRow{Cells: []any{value}})
	_, styledRow := appendRow(nil, WriteRow{Cells: []any{Cell{Value: value, Style: "x"}}})
	return map[string]*jsonFault{"the op": op, "Cell.Value": styled, "a row": row, "Cell.Value in a row": styledRow}
}

func TestAValueOfATypeThatIsNotListedIsAnErrorThatNamesTheTypeAlone(t *testing.T) {
	for name, values := range untaken {
		for i, value := range values {
			for place, fault := range cellFaults(value) {
				if want := "a " + name + noCellValue; fault == nil || fault.why != want {
					t.Errorf("the value %d in %s: got  %v\nwant %s", i, place, fault, want)
				}
			}
		}
	}
}

// taken are values of each type that [WriteSession.Cell] lists, but those with
// a format of their own, with the keys each is written as.
var taken = []struct {
	value any
	// row is the value in a row, plain its keys in a `cell` op, and styled the
	// keys in either with the style x of a [Cell].
	row, plain, styled string
}{
	{"007", `"007"`, `{"value":"007"}`, `{"style":"x","value":"007"}`},
	{true, `true`, `{"value":true}`, `{"style":"x","value":true}`},
	{int(-7), `-7`, `{"value":-7}`, `{"style":"x","value":-7}`},
	{int8(-7), `-7`, `{"value":-7}`, `{"style":"x","value":-7}`},
	{int16(-7), `-7`, `{"value":-7}`, `{"style":"x","value":-7}`},
	{int32(-7), `-7`, `{"value":-7}`, `{"style":"x","value":-7}`},
	{int64(-7), `-7`, `{"value":-7}`, `{"style":"x","value":-7}`},
	{uint(7), `7`, `{"value":7}`, `{"style":"x","value":7}`},
	{uint8(7), `7`, `{"value":7}`, `{"style":"x","value":7}`},
	{uint16(7), `7`, `{"value":7}`, `{"style":"x","value":7}`},
	{uint32(7), `7`, `{"value":7}`, `{"style":"x","value":7}`},
	{uint64(7), `7`, `{"value":7}`, `{"style":"x","value":7}`},
	{float32(0.1), `0.1`, `{"value":0.1}`, `{"style":"x","value":0.1}`},
	{float64(0.1), `0.1`, `{"value":0.1}`, `{"style":"x","value":0.1}`},
	{Text("007"), `{"string":"007"}`, `{"string":"007"}`, `{"string":"007","style":"x"}`},
	{Date{2024, 1, 31}, `{"date":"2024-01-31"}`, `{"date":"2024-01-31"}`, `{"date":"2024-01-31","style":"x"}`},
	{TimeOfDay{Hour: 8}, `{"time":"08:00:00.000"}`, `{"time":"08:00:00.000"}`, `{"style":"x","time":"08:00:00.000"}`},
	{time.Date(2024, 1, 31, 8, 30, 0, 0, time.UTC), `{"datetime":"2024-01-31T08:30:00.000"}`, `{"datetime":"2024-01-31T08:30:00.000"}`, `{"datetime":"2024-01-31T08:30:00.000","style":"x"}`},
	{36 * time.Hour, `{"duration":"36:00:00.000"}`, `{"duration":"36:00:00.000"}`, `{"duration":"36:00:00.000","style":"x"}`},
	{CellError{"#N/A"}, `{"error":"#N/A"}`, `{"error":"#N/A"}`, `{"error":"#N/A","style":"x"}`},
}

// writesCell reports whether value is written as the keys want.
func writesCell(t *testing.T, value any, want string) {
	t.Helper()
	members, fault := cellMembers(value)
	if fault != nil {
		t.Errorf("%T: %v", value, fault)
		return
	}
	if got, fault := optionJSON(members); fault != nil || string(got) != want {
		t.Errorf("%T: got  %s, %v\nwant %s", value, got, fault, want)
	}
}

// writesRow reports whether value is written as want in a row.
func writesRow(t *testing.T, value any, want string) {
	t.Helper()
	got, fault := appendRow(nil, WriteRow{Cells: []any{value}})
	if want = `{"cells":[` + want + `]}`; fault != nil || string(got) != want {
		t.Errorf("%T in a row: got  %s, %v\nwant %s", value, got, fault, want)
	}
}

func TestAValueOfEachTypeThatIsListedIsTaken(t *testing.T) {
	for _, tc := range taken {
		writesCell(t, tc.value, tc.plain)
		writesCell(t, Cell{Value: tc.value, Style: "x"}, tc.styled)
		writesRow(t, tc.value, tc.row)
		writesRow(t, Cell{Value: tc.value, Style: "x"}, tc.styled)
	}
	// Those that hold a format, which are no Value of a Cell, and nil.
	writesCell(t, nil, `{"value":null}`)
	writesCell(t, Formula{Text: "A1"}, `{"formula":"A1"}`)
	writesCell(t, map[string]any{"number": 7}, `{"number":7}`)
	writesRow(t, nil, `null`)
	writesRow(t, Cell{Style: "x"}, `{"style":"x"}`)
	writesRow(t, Formula{Text: "A1"}, `{"formula":"A1"}`)
	writesRow(t, map[string]any{"number": 7}, `{"number":7}`)
}

func TestWhatAnErrorNamesToGiveInsteadWritesTheLineThatWasMeant(t *testing.T) {
	for _, tc := range []struct {
		refused any
		instead func(*WriteSession) error
		line    string
	}{
		{
			Cell{Style: "x"},
			func(s *WriteSession) error { return s.StyleCell("S", "A1", "x", StyleCellOptions{}) },
			`{"at":"A1","op":"cell","sheet":"S","style":"x"}`,
		},
		{
			Cell{Value: Cell{Value: 1, Style: "x"}, Style: "x"},
			func(s *WriteSession) error {
				return s.Cell("S", "A1", Cell{Value: 1, Style: "x"}, CellOptions{})
			},
			`{"at":"A1","op":"cell","sheet":"S","style":"x","value":1}`,
		},
		{
			Cell{Value: Formula{Text: "A2"}, Style: "x"},
			func(s *WriteSession) error {
				return s.Cell("S", "A1", Formula{Text: "A2", Style: new("x")}, CellOptions{})
			},
			`{"at":"A1","formula":"A2","op":"cell","sheet":"S","style":"x"}`,
		},
		{
			Cell{Value: map[string]any{"string": "a"}, Style: "x"},
			func(s *WriteSession) error {
				return s.Cell("S", "A1", map[string]any{"string": "a", "style": "x"}, CellOptions{})
			},
			`{"at":"A1","op":"cell","sheet":"S","string":"a","style":"x"}`,
		},
	} {
		if op, fault := cellOp("S", "A1", tc.refused, CellOptions{}); fault == nil {
			t.Errorf("%#v is taken: %v", tc.refused, op)
		}
		same(t, sent(t, tc.instead), []string{tc.line})
	}
}

func TestTheResultOfAFormulaIsAStringABoolAnIntegerOrAFloat(t *testing.T) {
	for want, results := range map[string][]any{
		`{"formula":"A1"}`:                {nil},
		`{"formula":"A1","result":""}`:    {""},
		`{"formula":"A1","result":false}`: {false},
		`{"formula":"A1","result":7}`: {
			int(7), int8(7), int16(7), int32(7), int64(7), uint(7), uint8(7), uint16(7), uint32(7), uint64(7), float32(7), float64(7),
		},
	} {
		for _, result := range results {
			writesCell(t, Formula{Text: "A1", Result: result}, want)
		}
	}

	refuses := func(name string, result any) {
		_, fault := cellMembers(Formula{Text: "A1", Result: result})
		if want := "a " + name + " is no Result of a Formula: give a string, a bool, an integer or a finite float"; fault == nil || fault.Error() != want {
			t.Errorf("got  %v\nwant %s", fault, want)
		}
	}
	for name, values := range untaken {
		for _, value := range values {
			refuses(name, value)
		}
	}
	// Values that a cell takes, and a Result does not.
	for name, value := range map[string]any{
		"xlsxgraft.Text":          Text("a"),
		"xlsxgraft.Date":          Date{2024, 1, 31},
		"xlsxgraft.TimeOfDay":     TimeOfDay{},
		"time.Time":               time.Now(),
		"time.Duration":           time.Hour,
		"xlsxgraft.CellError":     CellError{"#N/A"},
		"xlsxgraft.Cell":          Cell{Value: 1},
		"xlsxgraft.Formula":       Formula{Text: "A1"},
		"map[string]interface {}": map[string]any{"number": 1},
	} {
		refuses(name, value)
	}
}
