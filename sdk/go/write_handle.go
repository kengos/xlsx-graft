package xlsxgraft

import (
	"fmt"
	"sync"
)

// chunkBytes is how much a session holds before it sends it.
const chunkBytes = 64 * 1024

// lineOrigin is what wrote a line of the session.
type lineOrigin struct {
	// call is the call of an op method, from 0; [noCall] when none did.
	call int
	// item is the row that the line starts with, from 0 in the rows given to
	// the call of a row method; [noItem] for any other line.
	item int
}

// noItem is the item of a line that no row method wrote.
const noItem = -1

// noCall is the call of a line that no call of an op method wrote.
const noCall = -1

// writeHandle holds the lines of one write session, sends them to the CLI,
// and keeps its state and which call wrote each line. Its lock is held while
// it sends, so ops are sent one at a time, in the order they were taken.
type writeHandle struct {
	process *writeProcess
	// lineLimit is the longest line made of the rows of a row method that go
	// in more than one.
	lineLimit int

	mu    sync.Mutex
	state sessionState
	// calls is how many calls of an op method there were.
	calls int
	// held are the lines not sent yet, each with its line feed, and origins
	// what wrote each.
	held    []byte
	origins []lineOrigin
	// sent is how many lines the engine read, the blank ones included.
	sent int
	// stoppedAt are the origins of the lines of the send the engine stopped
	// at.
	stoppedAt []lineOrigin
}

// newWriteHandle is a session on process whose first line is first, and whose
// rows go in lines of at most lineLimit bytes.
func newWriteHandle(process *writeProcess, lineLimit int, first []byte) *writeHandle {
	h := &writeHandle{process: process, lineLimit: lineLimit}
	h.hold(first, lineOrigin{noCall, noItem})
	return h
}

// op is one call of the op method name, whose line encode makes. encode is
// not called when the session takes no more ops.
func (h *writeHandle) op(name string, encode func() ([]byte, *jsonFault)) error {
	h.mu.Lock()
	defer h.mu.Unlock()
	call, takes, err := h.admit(name)
	if !takes {
		return err
	}
	line, fault := encode()
	if fault != nil {
		return h.refuse(call, name, fault)
	}
	h.hold(line, lineOrigin{call, noItem})
	if len(h.held) < chunkBytes {
		return nil
	}
	return h.flush()
}

// admit is the number of a call of the op method name, and whether the session
// takes it. When it does not, the method returns the error.
func (h *writeHandle) admit(name string) (int, bool, error) {
	h.state = h.state.interrupted(name + " was called: wait for the row method to return before another op")
	if takes, err := h.state.takes(); !takes {
		return noCall, false, err
	}
	call := h.calls
	h.calls++
	return call, true, nil
}

// refuse keeps the error of a call that was given what fault says, and returns
// it.
func (h *writeHandle) refuse(call int, name string, fault *jsonFault) error {
	err := fmt.Errorf("xlsxgraft: call %d: %s: %w", call, name, fault)
	h.state = h.state.faulted(err)
	return err
}

// stopped sends the lines held, and reports whether the session takes no more
// ops, as it does once ctx is done. While a row method reads its rows, no line
// is held.
func (h *writeHandle) stopped() bool {
	h.mu.Lock()
	defer h.mu.Unlock()
	if !h.state.stopped() {
		// The error is in the state.
		_ = h.flush()
	}
	return h.state.stopped()
}

// save ends the session of a build that returned nil: it sends the lines held
// and then line, the `save` op, when the workbook is to be saved. This is the
// only place that sends one, as the engine saves when its input ends after it,
// and the input ends however the session does. The lines held and line are sent
// apart so that a fault the engine finds at the save is not a stop at a line
// held. The error is the one the call returns instead of a result.
func (h *writeHandle) save(line []byte) error {
	h.mu.Lock()
	defer h.mu.Unlock()
	saves, err := h.state.saves(h.process.ctx.Err())
	if saves {
		// A send that ctx ended is told by the end of the CLI. The save is
		// not sent then: the workbook would lack the lines held.
		_ = h.flush()
		if !h.state.stopped() {
			h.process.last(line)
		}
	}
	h.state = h.state.ended()
	return err
}

// close ends the session however build ended, and sends nothing.
func (h *writeHandle) close() {
	h.mu.Lock()
	defer h.mu.Unlock()
	h.state = h.state.ended()
}

// originAt is what wrote line, counted from 1 with the blank lines, as the
// engine's diagnostics count it; its call is [noCall] too when it is not a line
// of the send the engine stopped at.
func (h *writeHandle) originAt(line int) lineOrigin {
	h.mu.Lock()
	defer h.mu.Unlock()
	if i := line - h.sent - 1; i >= 0 && i < len(h.stoppedAt) {
		return h.stoppedAt[i]
	}
	return lineOrigin{noCall, noItem}
}

func (h *writeHandle) hold(line []byte, origin lineOrigin) {
	h.held = append(append(h.held, line...), '\n')
	h.origins = append(h.origins, origin)
}

// flush sends the lines held, if any. The error is ctx's, when ctx ended the
// send or was done before it, also with no line held.
func (h *writeHandle) flush() error {
	if done := h.process.ctx.Err(); done != nil {
		h.state = h.state.unsent(done)
		return done
	}
	if len(h.origins) == 0 {
		return nil
	}
	read, done := h.process.send(h.held)
	if read {
		h.sent += len(h.origins) + h.process.blankLines
	} else {
		h.state = h.state.unsent(done)
		h.stoppedAt = h.origins
	}
	h.held, h.origins = h.held[:0], nil
	return done
}
