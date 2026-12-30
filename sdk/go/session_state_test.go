package xlsxgraft

import (
	"errors"
	"fmt"
	"testing"
)

// The table of the states of a write session (docs/sdk.md § Writing in an
// SDK): what each answers, and where each event takes it.

func TestEachStateAnswersAndMovesAsTheTableSays(t *testing.T) {
	kept, later, done := errors.New("kept"), errors.New("later"), errors.New("ctx done")
	unfinishedBuild := fmt.Errorf("%w: build returned nil: wait for the row method there", ErrRowsUnfinished)
	open := sessionState{}
	reading := sessionState{phase: phaseReading}
	stopped := sessionState{phase: phaseStopped}
	failed := sessionState{phase: phaseFailed, err: kept}
	closed := sessionState{phase: phaseClosed}

	for name, row := range map[string]struct {
		state sessionState
		// takes and answer are what an op method does with an op.
		takes   bool
		answer  error
		stopped bool
		// saves and end are what the session does when build returned nil,
		// ctx not done, and endDone what it returns when ctx is.
		saves        bool
		end, endDone error
		// The state after an error of an op, a send the engine did not read,
		// ctx done at a send, when Stopped is asked or when a row comes, the
		// end of the rows a row method reads, and the end of build.
		faulted, refused, cut, finished, ended sessionState
		// goesOn and left are what a row method that reads its rows does.
		goesOn bool
		left   error
	}{
		"open": {
			state: open, takes: true, saves: true, endDone: done,
			faulted:  sessionState{phase: phaseFailed, err: later},
			refused:  stopped,
			cut:      sessionState{phase: phaseFailed, err: done},
			finished: open,
			ended:    closed,
		},
		"reading": {
			// An op interrupts it before it is taken: below.
			state: reading, goesOn: true, end: unfinishedBuild, endDone: unfinishedBuild,
			faulted:  sessionState{phase: phaseFailed, err: later},
			refused:  stopped,
			cut:      sessionState{phase: phaseFailed, err: done},
			finished: open,
			ended:    closed,
		},
		"stopped": {
			state: stopped, stopped: true,
			faulted: stopped, refused: stopped, cut: stopped, finished: stopped, ended: closed,
		},
		"failed": {
			state: failed, answer: kept, left: kept, stopped: true, end: kept, endDone: kept,
			faulted: failed, refused: failed, cut: failed, finished: failed, ended: closed,
		},
		"closed": {
			state: closed, answer: ErrSessionClosed, left: ErrSessionClosed, stopped: true, end: ErrSessionClosed, endDone: ErrSessionClosed,
			faulted: closed, refused: closed, cut: closed, finished: closed, ended: closed,
		},
	} {
		t.Run(name, func(t *testing.T) {
			takes, answer := row.state.takes()
			saves, end := row.state.saves(nil)
			savesDone, endDone := row.state.saves(done)
			same(t, []any{takes, answer, row.state.stopped()}, []any{row.takes, row.answer, row.stopped})
			same(t, []any{saves, end, savesDone, endDone}, []any{row.saves, row.end, false, row.endDone})
			goesOn, left := row.state.reads()
			same(t, []any{goesOn, left}, []any{row.goesOn, row.left})
			same(t, row.state.faulted(later), row.faulted)
			same(t, row.state.unsent(nil), row.refused)
			same(t, row.state.unsent(done), row.cut)
			same(t, row.state.finished(), row.finished)
			same(t, row.state.ended(), row.ended)
			if row.state != reading {
				same(t, row.state.interrupted("an op"), row.state)
			}
		})
	}
	same(t, open.reading(), reading)
	same(t, reading.interrupted("an op"), sessionState{phase: phaseFailed, err: fmt.Errorf("%w: an op", ErrRowsUnfinished)})
}
