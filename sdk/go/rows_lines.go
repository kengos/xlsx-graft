package xlsxgraft

import (
	"fmt"
	"slices"
)

// rowsLines splits the rows of one call of a row method into the lines of one
// or more ops. It takes a row at a time, and holds those of one line alone. It
// neither reads the rows nor sends the lines.
type rowsLines struct {
	// head is each line up to its first row, and limit the longest line of
	// more than one row, without its line feed.
	head  []byte
	limit int
	// line is the line being made, without its end, and held how many rows it
	// has. taken is how many rows were taken in all.
	line        []byte
	held, taken int
	// row is the row taken last, kept for its memory alone.
	row []byte
}

// rowsLine is one line, without its line feed. Its first row is item, from 0 in
// the rows taken.
type rowsLine struct {
	json []byte
	item int
}

// newRowsLines are the lines of the op whose [rowsHead] is head.
func newRowsLines(head []byte, limit int) *rowsLines {
	return &rowsLines{head: head, limit: limit, line: slices.Clone(head)}
}

// rowsEnd is what follows the last row of a line.
const rowsEnd = "]}"

// add takes row. When the line being made has no room for it, it returns that
// line and starts the next with row; otherwise nil. A row that is alone longer
// than the limit has a line of its own.
func (l *rowsLines) add(row WriteRow) (*rowsLine, *jsonFault) {
	json, fault := appendRow(l.row[:0], row)
	if fault != nil {
		fault.path = append(fault.path, fmt.Sprintf("[%d]", l.taken), "rows")
		return nil, fault
	}
	l.row = json
	var complete *rowsLine
	if l.held > 0 && len(l.line)+len(",")+len(json)+len(rowsEnd) > l.limit {
		complete = l.end()
		l.line, l.held = slices.Clone(l.head), 0
	}
	if l.held > 0 {
		l.line = append(l.line, ',')
	}
	l.line = append(l.line, json...)
	l.held++
	l.taken++
	return complete, nil
}

// end is the line of the rows not returned yet, which has none when none was
// taken.
func (l *rowsLines) end() *rowsLine {
	return &rowsLine{json: append(l.line, rowsEnd...), item: l.taken - l.held}
}
