package xlsxgraft

// The op methods that write the content of one sheet (`xlsx-graft reference
// write-ops-content`).

// Cell writes value to the cell at of sheet (`B3`). On a sheet the session
// added, the cell must be after those written before it, row by row. On one
// the workbook had, the cell keeps its format, and a formula in it is
// discarded.
//
// The value is one of these:
//
//   - nil empties the cell, of a sheet the workbook had. The engine refuses it,
//     without a style, on a sheet the session added. With a style in the options
//     it is taken on both, as an empty cell with that format.
//   - a string, a bool, an integer of any of Go's types but uintptr, or a finite
//     float64 or float32. Text that looks like a number or a date stays text. A string
//     longer than 32,767 UTF-16 code units is cut to that length and saved, as
//     is the Result of a [Formula]: the [Result] is a success, with the
//     diagnostic `cell_truncated`. FailOn "warn" in the rules refuses it. A rune
//     such as 'a' is an integer to Go (97). The engine refuses an integer past
//     2^53, as a cell cannot hold each of them whole.
//   - [Text], text as well.
//   - [Date], [TimeOfDay], a [time.Time] (its clock time in its own location,
//     cut to the millisecond) and a [time.Duration] (an elapsed time, cut to the
//     millisecond toward zero; the engine refuses a negative one). To a workbook
//     each is a number: give it a style whose NumberFormat is one of a date or a
//     time, or it is shown, and read back, as a number. The engine refuses a
//     date before the first day of the workbook's date system, 1900-01-01 in a
//     new workbook (`date_out_of_range`).
//   - [CellError], an error value such as `#N/A`.
//   - [Cell], a value with a format, and [Formula].
//   - a map[string]any, a cell by the engine's names (`xlsx-graft reference
//     rows-json`): `{"string": "007", "style": "code"}`. Its keys are not
//     changed. Its values are those of JSON, as [WriteSession.RawOp] takes them
//     but a [json.Number]: a [Date] inside it is an error. Its key
//     `replaceFormat` is sent unless options.ReplaceFormat is true.
//
// The type of the value is taken as it is, and no value is converted. A value
// of any other type is an error that names the type: a type of the caller's own
// is not the type it is made of (a `type Price float64` is no float64 here), a
// pointer is not followed, nil or not, a []byte is no string, and a
// [json.Number] is no number. What such a value is in a cell, and what a nil of
// it is on the sheet written, is the caller's to say, with a value of a type of
// the list.
//
// NaN, an infinity, a string that is not UTF-8, a Date that is no day of the
// years 1 to 9999, a TimeOfDay past the ends of a day, a time.Time whose year
// is not from 1 to 9999, a Formula with no Text or only white space in it, a
// nil map, a map with the key `op`, `sheet` or `at`, a style given both by the
// value and by the options, and a Cell with a nil Value are errors too.
// [WriteSession.StyleCell] writes a format alone, and keeps the value. What the
// engine refuses, a style that is not declared among them, is in the [Result]
// and not in the error. On a sheet the workbook had, the engine refuses a value
// for a header cell of a table and for a cell that a formula the workbook had
// owns: the first cell of a shared formula, a cell of an array formula but its
// top-left one, and a cell of a data table. It takes one inside an array
// formula that the session wrote.
func (s *WriteSession) Cell(sheet, at string, value any, options CellOptions) error {
	return s.handle.op(callOf("Cell", sheet, at), func() ([]byte, *jsonFault) {
		op, fault := cellOp(sheet, at, value, options)
		if fault != nil {
			return nil, fault
		}
		return optionJSON(op)
	})
}

// StyleCell writes the format style, a name that [WriteSession.Style] declared,
// to the cell at of sheet, over the format it has. The cell keeps its value. An
// empty style is sent, and the engine refuses it in the [Result].
func (s *WriteSession) StyleCell(sheet, at, style string, options StyleCellOptions) error {
	return s.write(callOf("StyleCell", sheet, at), opLine{"op": "cell", "sheet": sheet, "at": at, "style": style}.optional("replaceFormat", whenTrue(options.ReplaceFormat)))
}

// Merge merges the cells of a range of sheet, such as `A1:B2`. The engine
// refuses, in the [Result], a range of one cell and one that overlaps another.
func (s *WriteSession) Merge(sheet, cells string, options MergeOptions) error {
	return s.write(callOf("Merge", sheet, cells), opLine{"op": "merge", "sheet": sheet, "range": cells}.optional("clearValues", whenTrue(options.ClearValues)))
}

// Unmerge removes the merge of a range of a sheet the workbook had, given with
// the corners it was merged with. The engine refuses another range in the
// [Result].
func (s *WriteSession) Unmerge(sheet, cells string) error {
	return s.write(callOf("Unmerge", sheet, cells), opLine{"op": "unmerge", "sheet": sheet, "range": cells})
}

// ColumnWidth gives the columns of sheet, such as `B` or `B:D`, a width in
// characters, from 0 to 255. A 0 is sent, and hides them;
// [WriteSession.ResetColumnWidth] removes the width. NaN and an infinity are
// errors. The engine refuses a width out of that range, in the [Result].
func (s *WriteSession) ColumnWidth(sheet, columns string, width float64) error {
	return s.write(callOf("ColumnWidth", sheet, columns), opLine{"op": "columnWidth", "sheet": sheet, "columns": columns, "width": width})
}

// ResetColumnWidth removes the width that the columns of a sheet the workbook
// had have of their own.
func (s *WriteSession) ResetColumnWidth(sheet, columns string) error {
	return s.write(callOf("ResetColumnWidth", sheet, columns), opLine{"op": "columnWidth", "sheet": sheet, "columns": columns, "width": nil})
}

// RowHeight gives a row, from 1, of a sheet the workbook had a height in
// points, from 0 to 409. A height of 0 is sent, and hides the row;
// [WriteSession.ResetRowHeight] removes the height. NaN and an infinity are
// errors. The engine refuses a height out of that range, and a sheet the
// session added: the height of a row there is the row's own, the key height of
// a row of the op rows.
func (s *WriteSession) RowHeight(sheet string, row int, height float64) error {
	return s.write(callOf("RowHeight", sheet, row), opLine{"op": "rowHeight", "sheet": sheet, "row": row, "height": height})
}

// ResetRowHeight removes the height that a row of a sheet the workbook had has
// of its own.
func (s *WriteSession) ResetRowHeight(sheet string, row int) error {
	return s.write(callOf("ResetRowHeight", sheet, row), opLine{"op": "rowHeight", "sheet": sheet, "row": row, "height": nil})
}

// FreezePanes freezes the first rows and the first columns of sheet. A 0
// freezes none, and both 0 remove the frozen panes the sheet has. The engine
// refuses a negative number.
func (s *WriteSession) FreezePanes(sheet string, rows, columns int) error {
	return s.write(callOf("FreezePanes", sheet), opLine{"op": "freezePanes", "sheet": sheet, "rows": rows, "columns": columns})
}

// ProtectSheet protects sheet, in place of the protection it has. With no
// options, the protection has no password and allows what Excel's does.
func (s *WriteSession) ProtectSheet(sheet string, options ProtectOptions) error {
	return s.write(callOf("ProtectSheet", sheet), opLine{"op": "protectSheet", "sheet": sheet}.
		optional("password", options.Password).
		optional("salt", options.Salt).
		optional("spinCount", options.SpinCount).
		optional("allow", options.Allow))
}

// UnprotectSheet removes the protection of a sheet the workbook had, one with
// a password too.
func (s *WriteSession) UnprotectSheet(sheet string) error {
	return s.write(callOf("UnprotectSheet", sheet), opLine{"op": "unprotectSheet", "sheet": sheet})
}
