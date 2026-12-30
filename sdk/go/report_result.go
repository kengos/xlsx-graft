package xlsxgraft

// The result of a finished CLI run that answers with one JSON object holding
// `ok`, `error` and `diagnostics` (docs/sdk.md § Running the CLI): the rules
// of its exit status, the same whatever the call reads beside those keys.

// reported reads the result of the finished CLI run ran, a command that
// prints its result with each exit status from 0 to highest. Any other
// status, or a status but 0 with no JSON object holding what the call reads,
// is `exit_status`; status 0 with no such object is `invalid_output`, naming
// expected. A CLI that a signal killed, or whose end could not be read, has
// status -1. content reads the call's own keys into the Result's Value,
// setting f.err when the object does not hold them.
func reported[T any](ran run, highest int, expected string, content func(f *fields, o object) T) Result[T] {
	if ran.status < 0 || ran.status > highest {
		return refused[T](exitStatus(ran))
	}
	f := &fields{}
	var o object
	o, f.err = objectOf([]byte(ran.stdout))
	r := reportOf(f, o)
	value := content(f, o)
	switch {
	case f.err == nil && r.ok:
		return Result[T]{Success: true, Value: value, Diagnostics: r.diagnostics}
	case f.err == nil:
		return Result[T]{Value: value, Diagnostics: r.diagnostics, Error: r.refused}
	case ran.status == 0:
		return refused[T](invalidOutput(expected, ran.stdout))
	default:
		return refused[T](exitStatus(ran))
	}
}
