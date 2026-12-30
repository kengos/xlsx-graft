package xlsxgraft

import (
	"fmt"
	"strings"
	"unicode"
	"unicode/utf8"
)

// The diagnostics of a CLI run that did not give a result (docs/sdk.md §
// Running the CLI), of a path that cannot go to the CLI, and of a temporary
// file that cannot be written. The codes are provisional, as the other SDKs'
// status codes are: the engine's own diagnostics replace them once the CLI
// reports some.

// quoteLimit is how much of the CLI's output a message quotes, in characters.
const quoteLimit = 200

// exitStatus is the CLI exiting with a status other than 0, a signal killing
// it, or its end not read at all.
func exitStatus(r run) Diagnostic {
	reason := fmt.Sprintf("the CLI exited with status %d", r.status)
	switch {
	case r.lost != nil:
		reason = fmt.Sprintf("the CLI's end could not be read (%v)", r.lost)
	case r.signal != 0:
		reason = fmt.Sprintf("the CLI was killed by signal %d", r.signal)
	}
	return problem("exit_status", quoting(reason, r.stderr))
}

// invalidOutput is the CLI exiting with 0, but printing no JSON object with
// expected, what the call reads from it (`a string "version"`).
func invalidOutput(expected, stdout string) Diagnostic {
	return problem("invalid_output", quoting("the CLI printed no JSON object with "+expected, stdout))
}

// pathProblem is why path cannot be an argument of the CLI (it is empty, or
// holds a NUL), or nil.
func pathProblem(path string) *Diagnostic {
	var d Diagnostic
	switch {
	case path == "":
		d = problem("invalid_arg", "a path must not be empty")
	case strings.ContainsRune(path, 0):
		d = problem("invalid_arg", "a path must not hold a NUL")
	default:
		return nil
	}
	return &d
}

// notWritten is what (`the workbook`) not written to a temporary file, for
// err.
func notWritten(what string, err error) Diagnostic {
	return problem("io", fmt.Sprintf("%s could not be written to a temporary file (%v)", what, err))
}

// quoting is reason, followed by the start of output, [quoted], when there is
// any.
func quoting(reason, output string) string {
	text := quoted(output)
	if text == "" {
		return reason
	}
	return reason + ": " + text
}

// quoted is the start of text as a message quotes it, "" when it holds
// nothing to quote.
//
// Runs of what is not graphic (control and format characters, line and
// paragraph separators) become one space, so the quote stays on one line, and
// text that is not UTF-8 keeps its printable ASCII alone. The cut is in
// characters, never through one.
func quoted(text string) string {
	keep := unicode.IsGraphic
	if !utf8.ValidString(text) {
		keep = func(r rune) bool { return r >= 0x20 && r <= 0x7e }
	}
	text = strings.Join(strings.FieldsFunc(text, func(r rune) bool { return !keep(r) }), " ")
	text = strings.Trim(text, " ")
	if runes := []rune(text); len(runes) > quoteLimit {
		text = string(runes[:quoteLimit]) + "..."
	}
	return text
}
