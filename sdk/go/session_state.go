package xlsxgraft

// sessionPhase is what a write session does with an op.
type sessionPhase int

const (
	// phaseOpen takes ops.
	phaseOpen sessionPhase = iota
	// phaseStopped is the engine reading no more: it refused an op, or ended.
	phaseStopped
	// phaseFailed is an error of the session's own, kept in err.
	phaseFailed
	// phaseClosed is build having ended.
	phaseClosed
)

// sessionState is the one state of a write session: what each call of it
// answers, and where each event takes it. It holds no line and sends none
// ([writeHandle] does). Only the open state is left for another by an event
// but the end of build, so what happened first is what the session says.
type sessionState struct {
	phase sessionPhase
	// err is the error [phaseFailed] keeps.
	err error
}

// takes reports whether an op is looked at and sent. When it is not, the op
// method returns the error, nil once the engine stopped: its reason is in the
// [Result], and an error here would take its place.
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

// stopped is what [WriteSession.Stopped] answers.
func (s sessionState) stopped() bool {
	return s.phase != phaseOpen
}

// saves reports whether the workbook is to be saved once build returned nil,
// ctx's error being done; or returns the error the call returns instead of a
// result. Neither is a session the engine stopped, whose result says why.
func (s sessionState) saves(done error) (bool, error) {
	if takes, err := s.takes(); !takes {
		return false, err
	}
	return done == nil, done
}

// faulted is the state after an op method made err.
func (s sessionState) faulted(err error) sessionState {
	if s.phase != phaseOpen {
		return s
	}
	return sessionState{phase: phaseFailed, err: err}
}

// unsent is the state after a send that the engine did not read whole, or that
// was not made as ctx was done: done is ctx's error, nil when it was not ctx
// that ended it. Why the engine read no more is told by the CLI's own result,
// not by the error of the write, which is another on each system.
func (s sessionState) unsent(done error) sessionState {
	switch {
	case done != nil:
		return s.faulted(done)
	case s.phase != phaseOpen:
		return s
	default:
		return sessionState{phase: phaseStopped}
	}
}

// ended is the state after build ended, however it did.
func (s sessionState) ended() sessionState {
	return sessionState{phase: phaseClosed}
}
