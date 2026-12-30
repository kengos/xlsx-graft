package xlsxgraft

import "errors"

// ErrSessionClosed is what the op methods of a [WriteSession] return once the
// function a [Writer]'s method handed the session to has ended.
var ErrSessionClosed = errors.New("xlsxgraft: the write session is closed: use it inside the function the Writer calls, and wait there for the goroutines that use it")

// ErrRowsUnfinished is what a session keeps, wrapped in an error that says
// what happened, when a row method of a [WriteSession] was still reading its
// rows and another op method was called, or the function returned nil, or when
// a panic or [runtime.Goexit] left the row method. Nothing is saved.
var ErrRowsUnfinished = errors.New("xlsxgraft: a row method had not finished reading its rows")

// WriteSession writes one workbook, handed to the function a [Writer]'s
// method calls. It is usable inside that function only.
//
// An op is one step of the session. The methods that write one hold it, and
// send what they hold to the engine once it is 64 KiB, when a row method is
// called, when [WriteSession.Stopped] is asked, and when the function returns.
// A row method has sent its rows when it returns. An op method that returns nil
// does not say that the engine took the op. When the engine refuses one, the
// session stops, the op methods send nothing more and return nil, and the
// [Result] of the [Writer]'s method says why; nothing is saved. An op method
// called after that does not look at its arguments, so that an error made of
// them does not take the place of the engine's reason.
//
// The error an op method returns is a mistake in its arguments, an error the
// rows of a row method gave, ctx's error, [ErrRowsUnfinished] or
// [ErrSessionClosed]. The session keeps the first one, or ctx's error when
// [WriteSession.Stopped], or a row method as a row comes, finds ctx done before
// any: until the function returns, every op after it sends nothing and returns
// the same error, and nothing is saved, even when the function drops the error
// and returns nil: the [Writer]'s method then returns it.
//
// The last argument of a method that has optional keys is a struct of them. A
// field that is nil, or false for a bool, is left out. Any other value is sent,
// 0, an empty string and an empty map too, and the engine refuses it, in the
// [Result], when it does not take it: AddSheetOptions{Position: new(0)} asks
// for position 0, and is refused.
//
// A sheet is named as the workbook names it, letter case aside. A method that
// says "a sheet the workbook had" is refused by the engine, in the [Result],
// for a sheet the session added.
//
// The methods may be called from several goroutines at once. Each op is sent
// whole, in the order of the calls. The function must wait for the goroutines
// it starts: an op written after it returned is [ErrSessionClosed] to the
// goroutine alone, and one that has not started cannot be told.
//
// While a row method ([WriteSession.Rows], [WriteSession.AppendRows],
// [WriteSession.ReplaceRows]) reads its rows, the session takes no other op,
// on any sheet: one called from another goroutine, or from the function that
// gives the rows, sends nothing and returns [ErrRowsUnfinished], which the
// session keeps. [WriteSession.Stopped] still answers. The function must wait
// for a row method too: when it returns nil before, the [Writer]'s method does
// not wait, and returns [ErrRowsUnfinished]. To write two sheets from one read,
// write their rows in batches, by turns, with [RowsOf].
type WriteSession struct {
	handle *writeHandle
}

// RawOp writes op as it is, by the engine's names (`xlsx-graft reference
// write-ops`): `{"op": "addSheet", "name": "Data"}`. The keys are not changed.
// It takes every op but `create`, `open` and `save`, which the [Writer] sends
// itself: the engine refuses the first two here, and a `save` is an error, as
// the workbook is saved when the function returns nil and never before.
//
// The values are nil, a string, a bool, an integer, a finite float, a
// [json.Number], a map[string]any and a []any, nested at most 512 deep (the
// engine takes fewer, and refuses the op), each of exactly that type: a
// [time.Time], a []string or a type of the caller's
// own is an error, as is a string that is not UTF-8. A nil map and a nil slice
// inside op are an empty object and an empty array. A float of a whole number
// is written as an integer, and past 2^53 with an exponent (`1e+18`), as the
// engine takes no integer there. Any other float32 is written with the fewest
// digits that read back as that float32 (`0.1`). The message of the error says
// where in op the value is.
func (s *WriteSession) RawOp(op map[string]any) error {
	return s.handle.op("RawOp", func() ([]byte, *jsonFault) { return rawOpJSON(op) })
}

// Stopped sends the ops written so far, waits until the engine has read them,
// and reports whether the session takes no more: the engine refused an op, an
// op method returned an error, ctx is done, or the session is closed. Ask it
// before work that would be for nothing, and in a loop that waits for
// something else. Once it found ctx done, the op methods return ctx's error.
//
// The function that gives the rows of a row method may ask it, to end early.
// While a row method reads, it sends nothing: it is false unless ctx is done or
// an op method returned an error. Asked from another goroutine, it waits while
// the row method sends rows to the engine.
//
// A true is always right. Where the pipe to the CLI holds more than 64 KiB
// (Linux with a page size above 4 KiB), it may still be false right after the
// op the engine refused, and is true at a later call.
func (s *WriteSession) Stopped() bool {
	return s.handle.stopped()
}
