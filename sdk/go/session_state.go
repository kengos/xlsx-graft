package xlsxgraft

import "fmt"

// sessionPhase is what a write session does with an op.
type sessionPhase int

const (
	// phaseOpen takes ops.
	phaseOpen sessionPhase = iota
	// phaseReading is a row method reading its rows: it alone writes ops.
	phaseReading
	// phaseStopped is the engine reading no more: it refused an op, or ended.
	phaseStopped
	// phaseFailed is an error of the session's own, kept in err.
	phaseFailed
	// phaseClosed is build having ended.
	phaseClosed
)

// sessionState is the one state of a write session: what each call of it
// answers, and where each event takes it. It holds no line and sends none
// ([writeHandle] does). Only the open and the reading state are left for
// another by an event but the end of build, so what happened first is what the
// session says.
type sessionState struct {
	phase sessionPhase
	// err is the error [phaseFailed] keeps.
	err error
}

// takes reports whether an op is looked at and sent. When it is not, the op
// method returns the error, nil once the engine stopped: its reason is in the
// [Result], and an error here would take its place. A call that comes while a
// row method reads is [sessionState.interrupted] first.
func (s sessionState) takes() (bool, error) {
	switch s.phase {
	case phaseOpen:
		return true, nil
	case phaseClosed:
		return false, ErrSessionClosed
	default:
		return false, s.err
	}
}

// reads reports whether the row method that reads its rows goes on. When it
// does not, it returns the error, as [sessionState.takes] says.
func (s sessionState) reads() (bool, error) {
	if s.phase == phaseReading {
		return true, nil
	}
	_, err := s.takes()
	return false, err
}

// stopped is what [WriteSession.Stopped] answers.
func (s sessionState) stopped() bool {
	return s.phase != phaseOpen && s.phase != phaseReading
}

// saves reports whether the workbook is to be saved once build returned nil,
// ctx's error being done; or returns the error the call returns instead of a
// result. Neither is a session the engine stopped, whose result says why.
func (s sessionState) saves(done error) (bool, error) {
	if takes, err := s.interrupted("build returned nil: wait for the row method there").takes(); !takes {
		return false, err
	}
	return done == nil, done
}

// reading is the open state once a row method starts to read its rows.
func (s sessionState) reading() sessionState {
	return sessionState{phase: phaseReading}
}

// finished is the state after a row method came to the end of its rows, and sent
// them. A state that is not reading stays: the engine may have stopped at them.
func (s sessionState) finished() sessionState {
	if s.phase != phaseReading {
		return s
	}
	return sessionState{phase: phaseOpen}
}

// interrupted is the state after something that must not happen while a row
// method reads its rows: how says what. It changes no other state.
func (s sessionState) interrupted(how string) sessionState {
	if s.phase != phaseReading {
		return s
	}
	return s.faulted(fmt.Errorf("%w: %s", ErrRowsUnfinished, how))
}

// faulted is the state after an op method made err.
func (s sessionState) faulted(err error) sessionState {
	if s.stopped() {
		return s
	}
	return sessionState{phase: phaseFailed, err: err}
}

// unsent is the state after a send that the engine did not read whole, or after
// ctx was found done, before a send or as a row came: done is ctx's error, nil
// when it was not ctx that ended it. Why the engine read no more is told by the
// CLI's own result, not by the error of the write, which is another on each
// system.
func (s sessionState) unsent(done error) sessionState {
	switch {
	case done != nil:
		return s.faulted(done)
	case s.stopped():
		return s
	default:
		return sessionState{phase: phaseStopped}
	}
}

// ended is the state after build ended, however it did.
func (s sessionState) ended() sessionState {
	return sessionState{phase: phaseClosed}
}
