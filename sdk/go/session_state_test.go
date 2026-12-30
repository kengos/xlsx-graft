package xlsxgraft

import (
	"errors"
	"testing"
)

// The table of the states of a write session (docs/sdk.md § Writing in an
// SDK): what each answers, and where each event takes it.

func TestEachStateAnswersAndMovesAsTheTableSays(t *testing.T) {
	kept, later, done := errors.New("kept"), errors.New("later"), errors.New("ctx done")
	open := sessionState{}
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
		// ctx done at a send or when Stopped is asked, and the end of build.
		faulted, refused, cut, ended sessionState
	}{
		"open": {
			state: open, takes: true, saves: true, endDone: done,
			faulted: sessionState{phase: phaseFailed, err: later},
			refused: stopped,
			cut:     sessionState{phase: phaseFailed, err: done},
			ended:   closed,
		},
		"stopped": {
			state: stopped, stopped: true,
			faulted: stopped, refused: stopped, cut: stopped, ended: closed,
		},
		"failed": {
			state: failed, answer: kept, stopped: true, end: kept, endDone: kept,
			faulted: failed, refused: failed, cut: failed, ended: closed,
		},
		"closed": {
			state: closed, answer: ErrSessionClosed, stopped: true, end: ErrSessionClosed, endDone: ErrSessionClosed,
			faulted: closed, refused: closed, cut: closed, ended: closed,
		},
	} {
		t.Run(name, func(t *testing.T) {
			takes, answer := row.state.takes()
			saves, end := row.state.saves(nil)
			savesDone, endDone := row.state.saves(done)
			same(t, []any{takes, answer, row.state.stopped()}, []any{row.takes, row.answer, row.stopped})
			same(t, []any{saves, end, savesDone, endDone}, []any{row.saves, row.end, false, row.endDone})
			same(t, row.state.faulted(later), row.faulted)
			same(t, row.state.unsent(nil), row.refused)
			same(t, row.state.unsent(done), row.cut)
			same(t, row.state.ended(), row.ended)
		})
	}
}
