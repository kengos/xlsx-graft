package xlsxgraft

// Cell is a value with a cell format, for a cell that has a format of its own.
// A cell without one is the value itself: `v`, not `Cell{Value: v}`.
//
//	session.Cell("Sales", "B2", xlsxgraft.Cell{Value: 12.5, Style: "money"}, xlsxgraft.CellOptions{})
//
// A format alone, without a value, is a Cell with a nil Value in a row, and
// [WriteSession.StyleCell] for a cell of its own.
type Cell struct {
	// Value is what [WriteSession.Cell] takes, but a Cell, a [Formula] (which
	// has a Style) and a map (which has the key `style`). [WriteSession.Cell]
	// refuses a nil Value.
	Value any
	// Style is the name of a style that [WriteSession.Style] declared. It is
	// required: an empty one is sent, and the engine refuses it
	// (`style_undeclared`), so that a name looked up in a map and not found
	// saves no workbook without the format.
	Style string
}

// Formula is a formula, for a cell. The fields but Text may be left out. Any
// value of them but nil is sent, an empty string too: the engine takes one as
// the Result, and refuses one as the Array or the Style.
type Formula struct {
	// Text is the formula without the leading `=`, its functions named as Excel
	// shows them: `SUM(B2:B9)`. One that is empty or only white space is an
	// error of this package, as the engine does not refuse it.
	Text string
	// Result is what the formula was last calculated to: a string, a number or
	// a bool. A string is cut as one of [WriteSession.Cell] is. Nil writes
	// none. Excel calculates it when it opens the workbook.
	Result any
	// Array makes it an array formula over this range, whose top-left cell is
	// the formula's own: `E3:G5`. Nil makes it none.
	Array *string
	// Style is the name of a style that [WriteSession.Style] declared. Nil
	// gives the cell no format of its own.
	Style *string
}

// Text is a string that a cell holds as text, whatever the type of its column
// is: `Text("007")`.
type Text string
