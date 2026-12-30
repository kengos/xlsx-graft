package xlsxgraft

// WriteOutput is what a write session wrote, the value of the [Result] of a
// [Writer]'s methods. A session that failed has one too, with no Workbook, no
// Sheets and no StylesPart.
type WriteOutput struct {
	// Workbook is the workbook written, for [Writer.CreateBytes] and
	// [Writer.OpenBytes]; nil for the methods that write to a path, and when
	// the session failed.
	Workbook []byte
	// Sheets are the sheets of the workbook written, in its order.
	Sheets []WriteOutputSheet
	// StylesPart says how many cell formats the workbook holds, nil when it
	// was not written.
	StylesPart *WriteOutputStylesPart
	// CarriedDiagnostics are the problems the workbook written has that the
	// workbook opened had before, which do not fail the session. Empty when
	// the workbook was not verified.
	CarriedDiagnostics []Diagnostic
	// Stop is the call the engine stopped the session at, nil when it did not
	// stop at one. Where the pipe to the CLI holds more than 64 KiB (Linux
	// with a page size above 4 KiB), it may be nil although the engine refused
	// an op; the line of the diagnostic is right then too.
	Stop *WriteOutputStop
}

// WriteOutputSheet is one sheet of the workbook a session wrote.
type WriteOutputSheet struct {
	Name string
	// Added is whether the session added the sheet.
	Added bool
	// FirstRow and LastRow are the numbers of the first and the last row the
	// session wrote to the sheet, from 1; nil when it wrote none. On a sheet
	// the workbook opened had, only the rows of `appendRows` and `replaceRows`
	// count.
	FirstRow, LastRow *int
	// RowsOp is `appendRows` or `replaceRows` when that op named a sheet the
	// workbook opened had, also one that wrote no row; nil for any other
	// sheet, which may have changed all the same.
	RowsOp *string
}

// WriteOutputStylesPart counts the cell formats of the workbook a session
// wrote.
type WriteOutputStylesPart struct {
	// CellFormats is how many cell formats the workbook has.
	CellFormats int
	// CellFormatsAdded is how many of them the session added.
	CellFormatsAdded int
}

// WriteOutputStop is where the engine stopped a session: at an op that is not
// valid, or that it refused. The [Result]'s diagnostics say why.
type WriteOutputStop struct {
	// Call is the call of the op method that wrote the op, from 0, every call
	// of an op method of the [WriteSession] counted.
	Call int
	// Item is the row of that call the engine stopped at, from 0, counted in
	// the rows given to a row method ([WriteSession.Rows],
	// [WriteSession.AppendRows], [WriteSession.ReplaceRows]), however many ops
	// they were sent in; it is not the row's number in the sheet. It is nil
	// when the fault is at none of them, such as a fault of the columns or of
	// the sheet, or a row that is alone longer than the engine takes, and for
	// any other call. It is always nil for [WriteSession.RawOp], also for an op
	// that holds rows: the diagnostic's Location["pointer"] says the row.
	Item *int
}
