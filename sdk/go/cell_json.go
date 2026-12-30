package xlsxgraft

import (
	"fmt"
	"maps"
	"reflect"
	"time"
)

// Writes the values a cell takes as the tagged cells of the engine's reference
// page `rows-json`, and refuses the others: a value written as another one
// than the caller meant would be a success.

// cellOp is the `cell` op that writes value to the cell at of sheet.
func cellOp(sheet, at string, value any, options CellOptions) (opLine, *jsonFault) {
	if cell, is := value.(Cell); is && cell.Value == nil {
		// In a row it is a format alone. Here it may be meant as one, or as an
		// empty cell with a format, and one of the two would lose the value.
		return nil, &jsonFault{why: "a Cell with a nil Value: StyleCell writes a style and keeps the value, and nil empties the cell"}
	}
	members, fault := cellMembers(value)
	if fault != nil {
		return nil, fault
	}
	op := opLine{"op": "cell", "sheet": sheet, "at": at}
	for _, key := range []string{"op", "sheet", "at"} {
		if _, has := members[key]; has {
			return nil, &jsonFault{why: fmt.Sprintf("the map has the key `%s`, which Cell sets itself", key)}
		}
	}
	if _, has := members["style"]; has && options.Style != nil {
		return nil, &jsonFault{why: "the style is given by the value and by CellOptions: give it once"}
	}
	maps.Copy(op, members)
	return op.optional("style", options.Style).optional("replaceFormat", whenTrue(options.ReplaceFormat)), nil
}

// cellMembers are the keys of the tagged cell that value is, in a `cell` op and
// in a row. A [Cell] with a nil Value is a format alone. The map returned may
// be the caller's own.
func cellMembers(value any) (opLine, *jsonFault) {
	switch v := value.(type) {
	case Cell:
		return styledCell(v)
	case Formula:
		return formulaCell(v)
	case map[string]any:
		if v == nil {
			return nil, &jsonFault{why: "a nil map is no cell value: give nil"}
		}
		return v, nil
	}
	return valueCell(value)
}

func styledCell(cell Cell) (opLine, *jsonFault) {
	switch cell.Value.(type) {
	case nil:
		return opLine{"style": cell.Style}, nil
	case Cell:
		return nil, &jsonFault{why: "a Cell in a Cell: give one, with one Style"}
	case Formula:
		return nil, &jsonFault{why: "a Formula in a Cell: give the Formula alone, with its Style"}
	case map[string]any:
		return nil, &jsonFault{why: "a map in a Cell: give the map alone, with its key `style`"}
	}
	members, fault := valueCell(cell.Value)
	if fault != nil {
		return nil, fault
	}
	members["style"] = cell.Style
	return members, nil
}

func formulaCell(formula Formula) (opLine, *jsonFault) {
	if formula.Text == "" {
		return nil, &jsonFault{why: "a Formula with no Text"}
	}
	if !isPlain(formula.Result) {
		return nil, misfit(formula.Result, "Result of a Formula")
	}
	return opLine{"formula": formula.Text}.
		optional("result", formula.Result).
		optional("array", formula.Array).
		optional("style", formula.Style), nil
}

// valueCell is the tagged cell of a value that has no format.
func valueCell(value any) (opLine, *jsonFault) {
	switch v := value.(type) {
	case Text:
		return opLine{"string": string(v)}, nil
	case Date:
		return dateCell(v)
	case TimeOfDay:
		return timeCell(v)
	case time.Time:
		return dateTimeCell(v)
	case time.Duration:
		return opLine{"duration": durationText(v)}, nil
	case CellError:
		return opLine{"error": v.Text}, nil
	}
	if !isPlain(value) {
		return nil, misfit(value, "cell value")
	}
	return opLine{"value": value}, nil
}

// isPlain reports whether value is one that JSON has and that a cell holds as
// it is.
func isPlain(value any) bool {
	switch value.(type) {
	case nil, bool, string, int, int8, int16, int32, int64, uint, uint8, uint16, uint32, uint64, float32, float64:
		return true
	}
	return false
}

func dateCell(date Date) (opLine, *jsonFault) {
	// time.Date moves a day that is none to another.
	at := time.Date(date.Year, date.Month, date.Day, 0, 0, 0, 0, time.UTC)
	if date.Year < 1 || date.Year > 9999 || at.Month() != date.Month || at.Day() != date.Day {
		return nil, &jsonFault{why: fmt.Sprintf("the Date %s is no day from 0001-01-01 to 9999-12-31", date)}
	}
	return opLine{"date": date.String()}, nil
}

func timeCell(clock TimeOfDay) (opLine, *jsonFault) {
	within := func(part, most int) bool { return part >= 0 && part <= most }
	if !within(clock.Hour, 23) || !within(clock.Minute, 59) || !within(clock.Second, 59) || !within(clock.Millisecond, 999) {
		return nil, &jsonFault{why: fmt.Sprintf("the TimeOfDay %s is no time of day: Hour is 0 to 23, Minute and Second are 0 to 59, and Millisecond is 0 to 999", clock)}
	}
	return opLine{"time": clock.String()}, nil
}

func dateTimeCell(at time.Time) (opLine, *jsonFault) {
	if year := at.Year(); year < 1 || year > 9999 {
		return nil, &jsonFault{why: fmt.Sprintf("the time.Time is in the year %d of its location: a cell takes the years 1 to 9999", year)}
	}
	// Format cuts what is past the millisecond, and rounds nothing.
	return opLine{"datetime": at.Format("2006-01-02T15:04:05.000")}, nil
}

// durationText is d as `h:mm:ss.sss`, the hours not wrapped at a day, cut to
// the millisecond toward zero. A negative one starts with `-`, which the
// engine refuses.
func durationText(d time.Duration) string {
	// Divided first: the shortest Duration has no negative of its own.
	ms, sign := int64(d/time.Millisecond), ""
	if ms < 0 {
		ms, sign = -ms, "-"
	}
	return fmt.Sprintf("%s%d:%02d:%02d.%03d", sign, ms/3_600_000, ms/60_000%60, ms/1000%60, ms%1000)
}

// misfit is value being no what (`cell value`), and what to give in its place.
func misfit(value any, what string) *jsonFault {
	of := reflect.TypeOf(value)
	give := "a float64 or a string"
	switch kind := of.Kind(); kind {
	case reflect.Pointer:
		give = "the value it points to"
	case reflect.Map:
		give = "a map[string]any"
	case reflect.Slice, reflect.Array:
		give = "one value for each cell"
		if of == reflect.TypeFor[[]byte]() {
			give = "string(value)"
		}
	case reflect.String, reflect.Bool, reflect.Float32, reflect.Float64,
		reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64,
		reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		give = kind.String() + "(value)"
	}
	return &jsonFault{why: fmt.Sprintf("a %s is no %s: give %s", quoted(of.String()), what, give)}
}
