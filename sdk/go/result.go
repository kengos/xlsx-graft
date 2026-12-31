package xlsxgraft

// Result is what every call into the engine returns: whether the call worked,
// the value when it did, why it did not when it stopped, and the diagnostics
// either way. Value is T's zero value on a failure, except for a view and a
// write.
//
// Error says why a read stopped short: the workbook or a sheet asked for was
// refused, or the CLI failed. A read can fail with Error nil too: one that a
// problem in its sheet stopped, whose diagnostics hold an error, as
// `xlsx-graft read`'s `ok` is false then. A call that is not a read (the
// engine's version) says why it failed in its diagnostics alone. A verify
// ([Verifier]) has no Value. Its Error is set when a file could not be read
// or written (`io`), when the path is empty or the path or a rule holds a NUL
// (`invalid_arg`), or when the CLI gave no result (`exit_status`,
// `invalid_output`). The faults of the workbook, the policy and the rules are
// in Diagnostics.
//
// A view ([Viewer]) has a Value, a [*Tree] or a [*Grid], also when it fails:
// a workbook that cannot be read gives a Tree of the parts that were read,
// perhaps none, and a sheet that is not found a Grid whose Sheet is nil. Value
// is nil only when this package did not get one: Error is `exit_status`,
// `invalid_output` or `invalid_arg`, or `io` for a temporary file that could
// not be written. The zero Result returned beside a non-nil error also has a
// nil Value. A file the CLI cannot open is an `io` Error with a Value.
//
// A write ([Writer]) has a Value, a [*WriteOutput], also when it fails: it then
// says which call the engine stopped at. Value is nil only when this package
// did not get one, as for a view; `io` is then also a workbook in memory that
// could not be read back from its temporary file.
type Result[T any] struct {
	Success     bool
	Value       T
	Diagnostics []Diagnostic
	Error       *Diagnostic
}

// Failed reports whether the call did not work.
func (r Result[T]) Failed() bool {
	return !r.Success
}

// Diagnostic is one thing the engine reported about a call.
//
// The engine's own diagnostics (a read's [Result.Diagnostics]) carry every
// field of the JSON every host prints, keys as written there. One this
// package makes itself, such as a CLI run that failed, is an "error" with no
// Args, Location, DecidedBy or Fix.
type Diagnostic struct {
	// Code is the stable, machine-readable part.
	Code string
	// Message is for people: one short line when it quotes a path, a name, a
	// location, the operating system's words or the CLI's stderr.
	Message string
	// Detail is Message with the text it quotes whole, line feeds and control
	// characters included, and "" when Message says it all, or when what it
	// cuts is the workbook's or the CLI's output. It is the engine's
	// `error.detail`, or this package's own for a diagnostic it makes, and
	// valid UTF-8. The engine's own diagnostics in [Result.Diagnostics] have
	// none (Args["detail"] of some codes is another thing: the workbook's
	// words); the one a failed [Version] puts there can have one.
	Detail string
	// Severity is "error", "warn" or "notice".
	Severity string
	// Args are the values the message names, by name.
	Args map[string]any
	// Location is where in the workbook: its part, cell or row, as the
	// engine says.
	Location map[string]any
	// DecidedBy is the rule or the source the engine followed, when it says.
	DecidedBy map[string]any
	// Fix is how to resolve it, when the caller can.
	Fix map[string]any
}

// problem is a diagnostic of this package's own.
func problem(code, message string) Diagnostic {
	return Diagnostic{Code: code, Message: message, Severity: "error"}
}

func ok[T any](value T) Result[T] {
	return Result[T]{Success: true, Value: value}
}

func failure[T any](diagnostics ...Diagnostic) Result[T] {
	return Result[T]{Diagnostics: diagnostics}
}
