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

// The JSON of the value of a `cell` op, and of any value.

func TestAValueOfACellOpIsTheKeysOfATaggedCell(t *testing.T) {
	for want, value := range map[string]any{
		`{"value":null}`:                         nil,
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

func TestACellTakesEachOfGosNumberTypes(t *testing.T) {
	for _, value := range []any{
		int(7), int8(7), int16(7), int32(7), int64(7), uint(7), uint8(7), uint16(7), uint32(7), uint64(7), float32(7), float64(7),
	} {
		for want, of := range map[string]any{
			`{"value":7}`:                 value,
			`{"style":"x","value":7}`:     Cell{Value: value, Style: "x"},
			`{"formula":"A1","result":7}`: Formula{Text: "A1", Result: value},
		} {
			members, fault := cellMembers(of)
			if fault != nil {
				t.Errorf("%T: %v", value, fault)
				continue
			}
			if got, err := optionJSON(members); err != nil || string(got) != want {
				t.Errorf("%T: got  %s, %v\nwant %s", value, got, err, want)
			}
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

// fuzzedKinds is how many kinds of value [fuzzedCell] makes.
const fuzzedKinds = 22

// fuzzedCell is the value of kind made of the parts, and the keys it must be
// read back as, all of them; nil when it is an error.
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
	switch kind % fuzzedKinds {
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
		if ok {
			want = map[string]any{"value": whole, "style": text}
		}
		return Cell{Value: whole, Style: text}, want
	case 12:
		if ok && strings.TrimSpace(text) != "" && finite {
			want = map[string]any{"formula": text, "result": number, "style": text}
		}
		return Formula{Text: text, Result: number, Style: &text}, want
	case 13:
		inside := []any{number, map[string]any{"k": text, "none": nil}}
		return map[string]any{text: inside}, when(ok && finite && text != "op" && text != "sheet" && text != "at", text, inside)
	case 14:
		return int(whole), when(true, "value", whole)
	case 15:
		return int8(whole), when(true, "value", int64(int8(whole)))
	case 16:
		return int16(whole), when(true, "value", int64(int16(whole)))
	case 17:
		return int32(whole), when(true, "value", int64(int32(whole)))
	case 18:
		return uint(whole), when(true, "value", uint64(whole))
	case 19:
		return uint8(whole), when(true, "value", uint64(uint8(whole)))
	case 20:
		return uint16(whole), when(true, "value", uint64(uint16(whole)))
	default:
		return uint32(whole), when(true, "value", uint64(uint32(whole)))
	}
}

// readsAs reports whether raw is the JSON of want: of a map, of its keys and no
// other.
func readsAs(raw json.RawMessage, want any) bool {
	into := func(to any) bool { return json.Unmarshal(raw, to) == nil }
	var text string
	switch v := want.(type) {
	case nil:
		return string(raw) == "null"
	case map[string]any:
		object, err := objectOf(raw)
		if err != nil || len(object) != len(v) {
			return false
		}
		for key, inside := range v {
			if value, has := object[key]; !has || !readsAs(value, inside) {
				return false
			}
		}
		return true
	case []any:
		var items []json.RawMessage
		if !into(&items) || len(items) != len(v) {
			return false
		}
		for i, inside := range v {
			if !readsAs(items[i], inside) {
				return false
			}
		}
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

// addCellSeeds gives f some values of each kind of [fuzzedCell].
func addCellSeeds(f *testing.F) {
	for kind := range uint8(fuzzedKinds) {
		f.Add(kind, "a\"\\\n\u2028é", int64(20240131), 0.1)
		f.Add(kind, "\xff", int64(math.MinInt64), math.Inf(1))
		f.Add(kind, " \n", int64(1), 1.5)
		f.Add(kind, "", int64(-1), -1e300)
		f.Add(kind, "at", int64(0x07e8<<16|2<<8|29), math.Copysign(0, -1))
		f.Add(kind, "x", int64(999<<24|59<<16|59<<8|23), float64(1<<53+2))
		f.Add(kind, "x", int64(1000<<24), 5e-324)
	}
}

// FuzzCellJSON writes any value of a cell to an op, which is one line of JSON
// that reads back as the value and holds nothing else, or is an error.
func FuzzCellJSON(f *testing.F) {
	addCellSeeds(f)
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
		want["op"], want["sheet"], want["at"] = "cell", "S", "A1"
		if strings.ContainsAny(string(line), "\n\r") || !readsAs(line, want) {
			t.Fatalf("%#v: %q is not one line that reads as %v", value, line, want)
		}
	})
}
