package xlsxgraft

import (
	"encoding/json"
	"fmt"
	"math"
	"strings"
	"testing"
	"time"
	"unicode/utf8"
)

// The JSON of a cell, as a row will hold it, and for any value.

func TestACellIsTheSameObjectInARow(t *testing.T) {
	for want, value := range map[string]any{
		`{"value":null}`:                         nil,
		`{"value":1}`:                            1,
		`{"date":"2024-01-31"}`:                  Date{2024, 1, 31},
		`{"style":"x"}`:                          Cell{Style: "x"},
		`{"style":""}`:                           Cell{},
		`{"style":"x","value":1}`:                Cell{Value: 1, Style: "x"},
		`{"formula":"A1","style":"x"}`:           Formula{Text: "A1", Style: new("x")},
		`{"at":"B2","style":"x"}`:                map[string]any{"at": "B2", "style": "x"},
		`{}`:                                     map[string]any{},
		`{"duration":"2562047:47:16.854"}`:       time.Duration(math.MaxInt64),
		`{"duration":"-2562047:47:16.854"}`:      time.Duration(math.MinInt64),
		`{"duration":"-0:00:00.001"}`:            -1_999_999 * time.Nanosecond,
		`{"datetime":"0001-01-01T00:00:00.000"}`: time.Time{},
		`{"datetime":"9999-12-31T23:59:59.999"}`: time.Date(9999, 12, 31, 23, 59, 59, 999_999_999, time.UTC),
	} {
		members, fault := cellMembers(value)
		if fault != nil {
			t.Errorf("%s: %v", want, fault)
			continue
		}
		if got, err := optionJSON(members); err != nil || string(got) != want {
			t.Errorf("got  %s, %v\nwant %s", got, err, want)
		}
	}
}

func TestACellDoesNotChangeTheCallersMap(t *testing.T) {
	cell := map[string]any{"string": "a"}

	op, fault := cellOp("S", "A1", cell, CellOptions{Style: new("x"), ReplaceFormat: true})

	if fault != nil || len(op) != 6 {
		t.Errorf("op = %v, %v", op, fault)
	}
	same(t, cell, map[string]any{"string": "a"})
}

// fuzzedCell is the value of kind made of the parts, and the keys it must be
// read back as; nil when it is an error.
func fuzzedCell(kind uint8, text string, whole int64, number float64) (value any, want map[string]any) {
	ok := utf8.ValidString(text)
	finite := !math.IsNaN(number) && !math.IsInf(number, 0)
	when := func(taken bool, key string, back any) map[string]any {
		if !taken {
			return nil
		}
		return map[string]any{key: back}
	}
	part := func(shift int) int { return int(int8(whole >> shift)) }
	switch kind % 14 {
	case 0:
		return text, when(ok, "value", text)
	case 1:
		return Text(text), when(ok, "string", text)
	case 2:
		return CellError{text}, when(ok, "error", text)
	case 3:
		return whole, when(true, "value", whole)
	case 4:
		return uint64(whole), when(true, "value", uint64(whole))
	case 5:
		return number, when(finite, "value", number)
	case 6:
		small := float32(number)
		return small, when(!math.IsNaN(float64(small)) && !math.IsInf(float64(small), 0), "value", small)
	case 7:
		return time.Duration(whole), when(true, "duration", time.Duration(whole).Truncate(time.Millisecond))
	case 8:
		at := time.Unix(whole%400_000_000_000, whole&0x3fffffff).In(time.FixedZone("", int(whole%50_000)))
		return at, when(at.Year() >= 1 && at.Year() <= 9999, "datetime", at)
	case 9:
		clock := TimeOfDay{part(0), part(8), part(16), int(int16(whole >> 24))}
		taken := min(clock.Hour, clock.Minute, clock.Second, clock.Millisecond) >= 0 && clock.Hour < 24 && clock.Minute < 60 && clock.Second < 60 && clock.Millisecond < 1000
		return clock, when(taken, "time", clock)
	case 10:
		date := Date{int(int16(whole >> 16)), time.Month(part(8)), part(0)}
		_, err := time.Parse(time.DateOnly, date.String())
		return date, when(err == nil && date.Year > 0 && date.Year < 10000, "date", date)
	case 11:
		return Cell{Value: whole, Style: text}, when(ok, "value", whole)
	case 12:
		return Formula{Text: text, Result: number}, when(ok && text != "" && finite, "result", number)
	default:
		return map[string]any{text: []any{number, map[string]any{"k": text}}}, when(ok && finite && text != "op" && text != "sheet" && text != "at", text, nil)
	}
}

// readsAs reports whether raw, the JSON of a key, is want.
func readsAs(raw json.RawMessage, want any) bool {
	into := func(to any) bool { return json.Unmarshal(raw, to) == nil }
	var text string
	switch v := want.(type) {
	case nil:
		return true
	case string:
		return into(&text) && text == v
	case int64:
		return string(raw) == fmt.Sprint(v)
	case uint64:
		return string(raw) == fmt.Sprint(v)
	case float64:
		var got float64
		// The engine takes no integer past 2^53.
		return into(&got) && got == v && (math.Abs(v) <= 1<<53 || strings.Contains(string(raw), "e"))
	case float32:
		var got float32
		return into(&got) && got == v
	case time.Duration:
		var hours, minutes, seconds, milliseconds int64
		if !into(&text) {
			return false
		}
		size, negative := strings.CutPrefix(text, "-")
		if n, err := fmt.Sscanf(size, "%d:%02d:%02d.%03d", &hours, &minutes, &seconds, &milliseconds); n != 4 || err != nil || minutes > 59 || seconds > 59 {
			return false
		}
		ms := ((hours*60+minutes)*60+seconds)*1000 + milliseconds
		if negative {
			ms = -ms
		}
		return ms == v.Milliseconds() && negative == (ms < 0)
	case time.Time:
		if !into(&text) {
			return false
		}
		got, err := time.ParseInLocation("2006-01-02T15:04:05.000", text, v.Location())
		past := v.Sub(got)
		return err == nil && past >= 0 && past < time.Millisecond
	case TimeOfDay:
		var got TimeOfDay
		if !into(&text) || len(text) != 12 {
			return false
		}
		n, err := fmt.Sscanf(text, "%02d:%02d:%02d.%03d", &got.Hour, &got.Minute, &got.Second, &got.Millisecond)
		return n == 4 && err == nil && got == v
	case Date:
		if !into(&text) {
			return false
		}
		got, err := time.Parse(time.DateOnly, text)
		return err == nil && got.Year() == v.Year && got.Month() == v.Month && got.Day() == v.Day
	}
	return false
}

// FuzzCellJSON writes any value of a cell to an op, which is one line of JSON
// that reads back as the value, or is an error.
func FuzzCellJSON(f *testing.F) {
	for kind := range uint8(14) {
		f.Add(kind, "a\"\\\n\u2028é", int64(20240131), 0.1)
		f.Add(kind, "\xff", int64(math.MinInt64), math.Inf(1))
		f.Add(kind, "", int64(-1), -1e300)
		f.Add(kind, "at", int64(0x07e8<<16|2<<8|29), math.Copysign(0, -1))
		f.Add(kind, "x", int64(999<<24|59<<16|59<<8|23), float64(1<<53+2))
		f.Add(kind, "x", int64(1000<<24), 5e-324)
	}
	f.Fuzz(func(t *testing.T, kind uint8, text string, whole int64, number float64) {
		value, want := fuzzedCell(kind, text, whole, number)
		op, fault := cellOp("S", "A1", value, CellOptions{})
		var line []byte
		var err error
		if fault == nil {
			line, fault = optionJSON(op)
		}
		if fault != nil {
			err = fault
		}

		if (err == nil) != (want != nil) {
			t.Fatalf("%#v: %s, error %v", value, line, err)
		}
		if err != nil {
			if message := err.Error(); !utf8.ValidString(message) || len(message) > 2000 || strings.ContainsAny(message, "\n\x00") {
				t.Fatalf("%#v: the message %q", value, message)
			}
			return
		}
		read, readErr := objectOf(line)
		if readErr != nil || strings.ContainsAny(string(line), "\n\r") {
			t.Fatalf("%#v: %q is no line of JSON: %v", value, line, readErr)
		}
		if !readsAs(read["op"], "cell") || !readsAs(read["sheet"], "S") || !readsAs(read["at"], "A1") {
			t.Fatalf("%#v: %s", value, line)
		}
		for key, back := range want {
			if raw, has := read[key]; !has || !readsAs(raw, back) {
				t.Fatalf("%#v: %s", value, line)
			}
		}
	})
}
