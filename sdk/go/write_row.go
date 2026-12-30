package xlsxgraft

import "iter"

// WriteRow is one row for a row method of a [WriteSession]
// ([WriteSession.Rows], [WriteSession.AppendRows], [WriteSession.ReplaceRows]).
// A row of cells alone may be given to [RowsOf] as a []any.
//
// A [Row] that [Rows] read is written again with
// `WriteRow{Number: &row.Number, Cells: row.Values}`. Its values come without
// their formats, so a date among them is shown as a number unless its [Column]
// has a Style. [WriteSession.Rows] says how to tell that all the rows were read.
type WriteRow struct {
	// Cells are the values of the row's cells from column A, each a value that
	// [WriteSession.Cell] takes. A string, a number and a bool must be of the
	// Type of their [Column]. No value is converted, as [WriteSession.Cell]
	// says: a nil pointer is an error, and is not the nil that writes no cell.
	// Nil is a cell that is not written, and a [Cell] with a nil Value is a cell
	// with a format alone. A row may have no cell.
	Cells []any
	// Number is the number of the row, from 1; it must be after the row before
	// it. Nil is the row after that one. The other numbers are sent, 0 too,
	// which the engine refuses.
	Number *int
	// Height is the height of the row in points, from 0 to 409. Nil gives it
	// none of its own, and 0 is sent, and hides the row.
	Height *float64
}

// RowsOf gives rows to a row method of a [WriteSession], each a []any of cells
// or a [WriteRow]:
//
//	session.Rows("Data", xlsxgraft.RowsOf([]any{"Item", "Total"}, []any{"a", 1}), xlsxgraft.RowsOptions{})
//
// No row at all is `RowsOf[[]any]()`. Rows that are read from somewhere, or too
// many to hold, are a function of the caller's own that yields them.
func RowsOf[R []any | WriteRow](rows ...R) iter.Seq2[WriteRow, error] {
	return func(yield func(WriteRow, error) bool) {
		for _, given := range rows {
			var row WriteRow
			switch r := any(given).(type) {
			case []any:
				row.Cells = r
			case WriteRow:
				row = r
			}
			if !yield(row, nil) {
				return
			}
		}
	}
}
