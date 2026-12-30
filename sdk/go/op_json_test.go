package xlsxgraft

import (
	"encoding/json"
	"math"
	"strings"
	"testing"
	"time"
	"unicode/utf8"
)

// The JSON of an op, and the errors of a value it does not take.

func TestAnOpIsOneLineOfJSONItsKeysInOrder(t *testing.T) {
	for want, value := range map[string]any{
		`{}`:                            nil,
		`{"a":null,"b":true,"c":false}`: map[string]any{"c": false, "b": true, "a": nil},
		`{"v":[-1,-2,-3,-4,-9223372036854775808]}`: map[string]any{"v": []any{-1, int8(-2), int16(-3), int32(-4), int64(math.MinInt64)}},
		`{"v":[1,2,3,4,18446744073709551615]}`:     map[string]any{"v": []any{uint(1), uint8(2), uint16(3), uint32(4), uint64(math.MaxUint64)}},
		`{"v":[3,0.1,-2.5,0.1,1e-07,0.000001]}`:    map[string]any{"v": []any{3.0, 0.1, -2.5, float32(0.1), 1e-7, 1e-6}},
		// The engine takes no integer past 2^53, and a float there is exact.
		`{"v":[9007199254740992,-9007199254740992,9.007199254740994e+15,-9.007199254740994e+15,1e+18]}`: map[string]any{"v": []any{
			float64(1 << 53), -float64(1 << 53), float64(1<<53 + 2), -float64(1<<53 + 2), 1e18,
		}},
		// A float32 of a whole number has all its digits, any other the fewest.
		`{"v":[123456792,-134217728,16777216,9007199254740992,1.152921504606847e+18,16.1,1e-07,0]}`: map[string]any{"v": []any{
			float32(123456792), -float32(1 << 27), float32(1 << 24), float32(1 << 53), float32(1 << 60), float32(16.1), float32(1e-7), float32(0),
		}},
		`{"v":[12,-0.5,1E+2]}`: map[string]any{"v": []any{json.Number("12"), json.Number("-0.5"), json.Number("1E+2")}},
		`{"v":[[],{},[],{}]}`:  map[string]any{"v": []any{[]any{}, map[string]any{}, []any(nil), map[string]any(nil)}},
		`{"a\"\\\u000a\u0000é<` + "\u2028" + `":"\u001f\u0009/&"}`: map[string]any{"a\"\\\n\x00é<\u2028": "\x1f\t/&"},
	} {
		op, _ := value.(map[string]any)
		got, err := rawOpJSON(op)
		var read any
		if err != nil || string(got) != want || json.Unmarshal(got, &read) != nil {
			t.Errorf("got  %s, %v\nwant %s", got, err, want)
		}
	}
}

// nested is a value depth objects and arrays deep.
func nested(depth int) any {
	var value any = 1
	for i := range depth {
		if i%2 == 0 {
			value = []any{value}
		} else {
			value = map[string]any{"k": value}
		}
	}
	return value
}

func TestAnOpIsNestedAtMost512Deep(t *testing.T) {
	at, err := rawOpJSON(map[string]any{"op": nested(511)})
	if err != nil || strings.Count(string(at), "[")+strings.Count(string(at), "{") != 512 {
		t.Errorf("512 deep: %v", err)
	}
	if _, err := rawOpJSON(map[string]any{"op": nested(512)}); err == nil || !strings.HasSuffix(err.Error(), "the maps and slices are nested more than 512 deep") {
		t.Errorf("513 deep: %v", err)
	}
	cycle := map[string]any{}
	cycle["self"] = cycle
	if _, err := rawOpJSON(cycle); err == nil || len(err.Error()) != 200+len("...: the maps and slices are nested more than 512 deep") || !strings.HasPrefix(err.Error(), "self.self.") {
		t.Errorf("a cycle: %v", err)
	}
}

func TestAnOpSaveIsNotWritten(t *testing.T) {
	got, err := rawOpJSON(saveOp)
	if want := `op: "save" is not the caller's to write: the Writer saves when build returns nil`; got != nil || err == nil || err.Error() != want {
		t.Errorf("got %q, %v", got, err)
	}
	for want, op := range map[string]map[string]any{
		`{"op":"Save"}`:                   {"op": "Save"},
		`{"name":"save","op":"addSheet"}`: addSheet("save"),
		`{"op":{"op":"save"}}`:            {"op": saveOp},
	} {
		if got, err := rawOpJSON(op); err != nil || string(got) != want {
			t.Errorf("got  %s, %v\nwant %s", got, err, want)
		}
	}
}

func TestADefaultIsBoundByTheDepthOfItsOp(t *testing.T) {
	at, err := WriteCreateOptions{Default: map[string]any{"k": nested(510)}}.lines()
	if err != nil || strings.Count(string(at.first), "[")+strings.Count(string(at.first), "{") != 512 {
		t.Errorf("511 deep: %.100s, %v", at.first, err)
	}
	past, err := WriteCreateOptions{Default: map[string]any{"k": nested(511)}}.lines()
	if err == nil || !strings.HasPrefix(err.Error(), "xlsxgraft: Default: k[0].k[0]") || !strings.HasSuffix(err.Error(), ": the maps and slices are nested more than 512 deep") {
		t.Errorf("512 deep: %v", err)
	}
	same(t, past, sessionLines{})
}

type named string

func TestAValueThatIsNoJSONIsAnErrorThatSaysWhere(t *testing.T) {
	takes := ": give nil, a string, a bool, an integer, a finite float, a json.Number, a map[string]any or a []any"
	for want, op := range map[string]map[string]any{
		"v: NaN is not a number JSON has":                            {"v": math.NaN()},
		"v: +Inf is not a number JSON has":                           {"v": math.Inf(1)},
		"v: -Inf is not a number JSON has":                           {"v": float32(math.Inf(-1))},
		"rows[1].at[0]: a string that is not UTF-8":                  {"rows": []any{1, map[string]any{"at": []any{"a\xff"}}}},
		`a.b: a key that is not UTF-8: "key"`:                        {"a": map[string]any{"b": map[string]any{"key\xff": 1}}},
		`a key that is not UTF-8: ""`:                                {"\xff": 1},
		"v: the type time.Time is not written as JSON" + takes:       {"v": time.Now()},
		"v: the type []string is not written as JSON" + takes:        {"v": []string{"a"}},
		"v: the type xlsxgraft.named is not written as JSON" + takes: {"v": named("a")},
		"v: the type *int is not written as JSON" + takes:            {"v": new(int)},
		"v: the type []uint8 is not written as JSON" + takes:         {"v": []byte("1\n2")},
		`v: the json.Number "1 {}" is not a number JSON has`:         {"v": json.Number("1\n{}")},
		`v: the json.Number "" is not a number JSON has`:             {"v": json.Number("")},
		`v: the json.Number "01" is not a number JSON has`:           {"v": json.Number("01")},
		`v: the json.Number "12" is not a number JSON has`:           {"v": json.Number("12\n")},
	} {
		if got, err := rawOpJSON(op); got != nil || err == nil || err.Error() != want {
			t.Errorf("got  %q, %v\nwant %s", got, err, want)
		}
	}
}

func TestTheOptionDefaultTakesNoJSONNumber(t *testing.T) {
	_, err := WriteCreateOptions{Default: map[string]any{"rowHeight": json.Number("1")}}.lines()

	if want := "xlsxgraft: Default: rowHeight: the type json.Number is not written as JSON: give nil, a string, a bool, an integer, a finite float, a map[string]any or a []any"; err == nil || err.Error() != want {
		t.Errorf("error = %v", err)
	}
}

func TestTheErrorOfAnOpIsBoundHoweverLongItsKeysAndValuesAre(t *testing.T) {
	long := strings.Repeat("長\n", 1<<14)
	for name, op := range map[string]map[string]any{
		"a key":           {long: math.NaN()},
		"keys":            {long: map[string]any{long: math.NaN()}},
		"a key not UTF-8": {strings.Repeat("a", 1<<16) + "\xff": 1},
		"a string":        {"v": long + "\xff"},
		"a json.Number":   {long: json.Number(long)},
		"a type":          {"v": struct{ AVeryLongNameOfAFieldThatGoesOnAndOnAndOnAndOnAndOn, AnotherVeryLongNameOfAFieldThatGoesOnAndOnAndOnAndOn, AThirdVeryLongNameOfAFieldThatGoesOnAndOnAndOnAndOnAndOn, AFourthVeryLongNameOfAFieldThatGoesOnAndOn int }{}},
	} {
		_, err := rawOpJSON(op)

		if err == nil || utf8.RuneCountInString(err.Error()) > 600 || !utf8.ValidString(err.Error()) || strings.Contains(err.Error(), "\n") {
			t.Errorf("%s: %.700v", name, err)
		}
	}
}
