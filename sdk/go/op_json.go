package xlsxgraft

import (
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"unicode/utf8"
)

// Writes an op, or a value inside one, as JSON on one line.
//
// It goes through the value itself, as json.Marshal writes a struct, a
// time.Time or a type of the caller's as what the engine does not mean, and
// turns text that is not UTF-8 into other text, both without an error.

// jsonDepth is how deep maps and slices may be nested, the outermost counted.
const jsonDepth = 512

// rawOpJSON is op, which may hold a [json.Number], as JSON. An op `save` is
// an error: the engine saves when its input ends after one, however the
// session ends ([writeHandle.save]). The error is a [*jsonFault].
func rawOpJSON(op map[string]any) ([]byte, error) {
	if op["op"] == "save" {
		return nil, &jsonFault{path: []string{".op"}, why: `"save" is not the caller's to write: the Writer saves when build returns nil`}
	}
	line, fault := jsonEncoder{numbers: true}.object(nil, op, 1)
	if fault != nil {
		return nil, fault
	}
	return line, nil
}

// optionJSON is op, one this package makes from the options of a call, as
// JSON.
func optionJSON(op map[string]any) ([]byte, *jsonFault) {
	return jsonEncoder{}.object(nil, op, 1)
}

// jsonFault is a value that is not written.
type jsonFault struct {
	// path are the keys (`.key`) and the indexes (`[3]`) that lead to the
	// value, the innermost first.
	path []string
	why  string
}

// Error quotes at most [quoteLimit] characters of the path.
func (f *jsonFault) Error() string {
	if len(f.path) == 0 {
		return f.why
	}
	path := slices.Clone(f.path)
	slices.Reverse(path)
	return quoted(strings.TrimPrefix(strings.Join(path, ""), ".")) + ": " + f.why
}

// jsonEncoder appends values to JSON.
type jsonEncoder struct {
	// numbers is whether a json.Number is a value.
	numbers bool
}

// value appends value, which is at depth when it is a map or a slice.
func (e jsonEncoder) value(out []byte, value any, depth int) ([]byte, *jsonFault) {
	switch v := value.(type) {
	case nil:
		return append(out, "null"...), nil
	case bool:
		return strconv.AppendBool(out, v), nil
	case string:
		return appendText(out, v)
	case int:
		return strconv.AppendInt(out, int64(v), 10), nil
	case int8:
		return strconv.AppendInt(out, int64(v), 10), nil
	case int16:
		return strconv.AppendInt(out, int64(v), 10), nil
	case int32:
		return strconv.AppendInt(out, int64(v), 10), nil
	case int64:
		return strconv.AppendInt(out, v, 10), nil
	case uint:
		return strconv.AppendUint(out, uint64(v), 10), nil
	case uint8:
		return strconv.AppendUint(out, uint64(v), 10), nil
	case uint16:
		return strconv.AppendUint(out, uint64(v), 10), nil
	case uint32:
		return strconv.AppendUint(out, uint64(v), 10), nil
	case uint64:
		return strconv.AppendUint(out, v, 10), nil
	case float32:
		return appendFloat(out, float64(v), 32)
	case float64:
		return appendFloat(out, v, 64)
	case map[string]any:
		return e.object(out, v, depth)
	case []any:
		return e.array(out, v, depth)
	case json.Number:
		if e.numbers {
			return appendNumber(out, v)
		}
	}
	return nil, &jsonFault{why: fmt.Sprintf("the type %s is not written as JSON: give %s", quoted(fmt.Sprintf("%T", value)), e.takes())}
}

// takes are the types of the values e writes, for a message.
func (e jsonEncoder) takes() string {
	number := ""
	if e.numbers {
		number = "a json.Number, "
	}
	return "nil, a string, a bool, an integer, a finite float, " + number + "a map[string]any or a []any"
}

// object appends value by its keys in order, so the same map is always the
// same line. A nil map is an empty object.
func (e jsonEncoder) object(out []byte, value map[string]any, depth int) ([]byte, *jsonFault) {
	if depth > jsonDepth {
		return nil, tooDeep()
	}
	out = append(out, '{')
	for i, key := range slices.Sorted(maps.Keys(value)) {
		if i > 0 {
			out = append(out, ',')
		}
		var fault *jsonFault
		if out, fault = appendText(out, key); fault != nil {
			return nil, &jsonFault{why: fmt.Sprintf(`a key that is not UTF-8: "%s"`, quoted(key))}
		}
		if out, fault = e.value(append(out, ':'), value[key], depth+1); fault != nil {
			fault.path = append(fault.path, "."+key)
			return nil, fault
		}
	}
	return append(out, '}'), nil
}

// array appends value. A nil slice is an empty array.
func (e jsonEncoder) array(out []byte, value []any, depth int) ([]byte, *jsonFault) {
	if depth > jsonDepth {
		return nil, tooDeep()
	}
	out = append(out, '[')
	for i, item := range value {
		if i > 0 {
			out = append(out, ',')
		}
		var fault *jsonFault
		if out, fault = e.value(out, item, depth+1); fault != nil {
			fault.path = append(fault.path, fmt.Sprintf("[%d]", i))
			return nil, fault
		}
	}
	return append(out, ']'), nil
}

func tooDeep() *jsonFault {
	return &jsonFault{why: fmt.Sprintf("the maps and slices are nested more than %d deep", jsonDepth)}
}

// appendText appends text as a JSON string, escaping only what JSON asks for.
func appendText(out []byte, text string) ([]byte, *jsonFault) {
	if !utf8.ValidString(text) {
		return nil, &jsonFault{why: "a string that is not UTF-8"}
	}
	out = append(out, '"')
	plain := 0
	for i := range len(text) {
		c := text[i]
		if c >= 0x20 && c != '"' && c != '\\' {
			continue
		}
		out = append(out, text[plain:i]...)
		plain = i + 1
		if c < 0x20 {
			out = fmt.Appendf(out, `\u%04x`, c)
		} else {
			out = append(out, '\\', c)
		}
	}
	return append(append(out, text[plain:]...), '"'), nil
}

// exactWhole is 2^53, the largest whole number up to which a float64 holds
// each: the engine takes no integer past it (`inexact_integer`).
const exactWhole = 1 << 53

// appendFloat appends value, a float of bits, with the fewest digits that read
// back as it. A whole number is written as a float of 64 bits: the fewest
// digits of a float32 are those of another whole number past 2^24. It has an
// exponent past [exactWhole], where digits alone would be an integer to the
// engine, and below 1e-6, where they would be many.
func appendFloat(out []byte, value float64, bits int) ([]byte, *jsonFault) {
	if math.IsNaN(value) || math.IsInf(value, 0) {
		return nil, &jsonFault{why: fmt.Sprintf("%v is not a number JSON has", value)}
	}
	if value == math.Trunc(value) {
		bits = 64
	}
	format := byte('f')
	if size := math.Abs(value); size > exactWhole || (size < 1e-6 && size != 0) {
		format = 'e'
	}
	return strconv.AppendFloat(out, value, format, -1, bits), nil
}

// jsonNumber is a number as JSON writes one.
var jsonNumber = regexp.MustCompile(`^-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][-+]?[0-9]+)?$`)

// appendNumber appends number as it is written.
func appendNumber(out []byte, number json.Number) ([]byte, *jsonFault) {
	if !jsonNumber.MatchString(number.String()) {
		return nil, &jsonFault{why: fmt.Sprintf(`the json.Number "%s" is not a number JSON has`, quoted(number.String()))}
	}
	return append(out, number...), nil
}
