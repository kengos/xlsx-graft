package xlsxgraft

import "iter"

// The op methods that write many rows (`xlsx-graft reference rows-json`).

// Rows writes rows to sheet, one the session added, from the top down. Each is
// the row after the one before it, also of an earlier call, unless it gives its
// Number.
//
//	session.Rows("Data", xlsxgraft.RowsOf([]any{"Item", "Total"}, []any{"a", 12.5}), xlsxgraft.RowsOptions{})
//
// The rows are read one at a time, and sent as they fill 64 KiB (less when the
// policy's `maxOpsLineBytes` is less), so any number of them takes no more
// memory. [RowsOf] gives rows that are held already. Others are a function that
// yields each, and an error when it cannot go on:
//
//	err := session.Rows("Data", func(yield func(xlsxgraft.WriteRow, error) bool) {
//		for records.Next() {
//			var name string
//			var total float64
//			err := records.Scan(&name, &total)
//			if !yield(xlsxgraft.WriteRow{Cells: []any{name, total}}, err) {
//				return
//			}
//		}
//		if err := records.Err(); err != nil {
//			yield(xlsxgraft.WriteRow{}, err)
//		}
//	}, xlsxgraft.RowsOptions{})
//
// Cells may be used again for the next row once yield returned.
//
// # The error
//
// It is as [WriteSession] says for every op method. An error that the rows
// yield is returned as it is, and the session keeps it, so nothing is saved. A
// value that no cell takes ([WriteSession.Cell] lists those one does), and rows
// that are nil, are errors too. No more rows are read after any error.
//
// What the engine refuses is in the [Result] and not in the error: no more rows
// are read then, and none when it refused an op before them. Its Value.Stop
// says which row it was. Rows that were read may not have come to the engine
// yet, and up to 64 KiB of them are read after the one it refuses.
//
// # While the rows are read
//
// The session takes no other op until Rows returns, on any sheet. One called
// from the function that gives the rows, or from another goroutine, sends
// nothing and returns [ErrRowsUnfinished]; so do Rows, once it is given the
// next row, and the [Writer]'s method, and nothing is saved.
// [WriteSession.Stopped] may be asked: it sends nothing then.
//
// Rows may run on a goroutine of its own, but the function given to the
// [Writer] must wait for it. If it returns nil before, the Writer's method does
// not wait for the rows either: it returns [ErrRowsUnfinished] and saves
// nothing, also when the engine had refused an op, and Rows returns
// [ErrSessionClosed] once it is given the next row. A panic of the function
// that gives the rows goes on through Rows, and nothing is saved when it is
// recovered.
//
// To write one read to two sheets, gather some hundreds of rows for each, and
// write them by turns with [RowsOf]: a call goes on below the rows of the one
// before it. Each call waits until the engine has read its rows, so a call for
// every row is slow.
//
// The function may read another workbook as it goes: call [Open] in the function
// given to the Writer, and Rows inside Open's, yielding a [WriteRow] of each
// [Row] of the sheet.
func (s *WriteSession) Rows(sheet string, rows iter.Seq2[WriteRow, error], options RowsOptions) error {
	return s.handle.rows(callOf("Rows", sheet), "rows", sheet, rows, options)
}

// AppendRows writes rows after the last row of sheet, one the workbook had. The
// rows are given and read as [WriteSession.Rows] says, and so is the error: the
// session takes no other op until it returns, and the function given to the
// [Writer] must wait for it.
func (s *WriteSession) AppendRows(sheet string, rows iter.Seq2[WriteRow, error], options RowsOptions) error {
	return s.handle.rows(callOf("AppendRows", sheet), "appendRows", sheet, rows, options)
}

// ReplaceRows writes rows in place of all the rows of sheet, one the workbook
// had, from row 1; no row at all empties the sheet. A second call for the sheet
// goes on below the rows of the first. The rows are given and read as
// [WriteSession.Rows] says, and so is the error: the session takes no other op
// until it returns, and the function given to the [Writer] must wait for it.
func (s *WriteSession) ReplaceRows(sheet string, rows iter.Seq2[WriteRow, error], options RowsOptions) error {
	return s.handle.rows(callOf("ReplaceRows", sheet), "replaceRows", sheet, rows, options)
}
