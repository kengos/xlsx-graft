package xlsxgraft

import (
	"fmt"
	"strings"
)

// opLine is the op an op method writes, or an object in one, by the engine's
// keys. [optionJSON] writes it.
type opLine map[string]any

// optional is line with the key of an argument that may be left out, unless
// value says that it is: nil, a nil pointer, a nil map and a nil slice do. Any
// other value is sent, 0, an empty string and an empty map too, so that the
// engine refuses a zero value given by mistake, and no workbook is saved without
// what it was given for. No other code leaves a key out of an op method's line.
func (line opLine) optional(key string, value any) opLine {
	switch v := value.(type) {
	case nil:
	case *int:
		if v != nil {
			line[key] = *v
		}
	case *string:
		if v != nil {
			line[key] = *v
		}
	case *float64:
		if v != nil {
			line[key] = *v
		}
	case *bool:
		if v != nil {
			line[key] = *v
		}
	case *HyperlinkTarget:
		if v != nil {
			line[key] = map[string]any(opLine{"sheet": v.Sheet}.optional("range", v.Range))
		}
	case []Column:
		if v != nil {
			line[key] = columnsJSON(v)
		}
	case map[string]any:
		if v != nil {
			line[key] = v
		}
	case map[string]bool:
		if v != nil {
			object := make(map[string]any, len(v))
			for name, allowed := range v {
				object[name] = allowed
			}
			line[key] = object
		}
	default:
		line[key] = value
	}
	return line
}

// whenTrue is flag for [opLine.optional]: false is leaving it out, for a key
// the engine takes as false then.
func whenTrue(flag bool) any {
	if flag {
		return true
	}
	return nil
}

// write is one call of an op method whose line is op.
func (s *WriteSession) write(method string, op opLine) error {
	return s.handle.op(method, func() ([]byte, *jsonFault) {
		line, fault := optionJSON(op)
		if fault != nil {
			// The key `range` is the argument cells of a method, as Go keeps
			// the word to itself.
			if outermost := len(fault.path) - 1; fault.path[outermost] == ".range" {
				fault.path[outermost] = ".cells"
			}
		}
		return line, fault
	})
}

// callOf is the call of an op method as an error names it, with the arguments
// that say what it writes to, strings and ints: `Cell("Sales", "B2")`.
func callOf(method string, arguments ...any) string {
	shown := make([]string, len(arguments))
	for i, argument := range arguments {
		if text, is := argument.(string); is {
			argument = `"` + quoted(text) + `"`
		}
		shown[i] = fmt.Sprint(argument)
	}
	return method + "(" + strings.Join(shown, ", ") + ")"
}
