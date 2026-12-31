package xlsxgraft

import (
	"fmt"
	"strings"
)

// The diagnostics of a CLI run that did not give a result (docs/sdk.md §
// Running the CLI), of a path that cannot go to the CLI, and of a temporary
// file that cannot be written. The codes are provisional, as the other SDKs'
// status codes are: the engine's own diagnostics replace them once the CLI
// reports some.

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
	whole := reason
	// The white space at the ends of stderr is no part of it, such as the
	// line feed it ends with.
	if stderr := strings.Trim(valid(r.stderr), asciiSpace); stderr != "" {
		whole += ": " + stderr
	}
	return told("exit_status", quoting(reason, r.stderr), whole)
}

// asciiSpace is the white space of ASCII.
const asciiSpace = " \t\n\v\f\r"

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
	return problemQuoting("io", err.Error(), func(why string) string {
		return fmt.Sprintf("%s could not be written to a temporary file (%s)", what, why)
	})
}

// problemQuoting is a diagnostic of this package's own whose message is the
// sentence say makes of text, the caller's or the operating system's: of text
// [quoted] in Message, and of all of it in Detail when that is another
// sentence.
func problemQuoting(code, text string, say func(string) string) Diagnostic {
	return told(code, say(quoted(text)), say(valid(text)))
}

// told is a diagnostic of this package's own that says message, with whole,
// what it would say were nothing cut, as its Detail when that is not message.
func told(code, message, whole string) Diagnostic {
	d := problem(code, message)
	if whole != message {
		d.Detail = whole
	}
	return d
}

// quoting is reason, followed by the start of output on one line, when there
// is any. The spaces at the output's ends are no part of it: they go before
// the cut.
func quoting(reason, output string) string {
	text := strings.Trim(oneLine(output), " ")
	if text == "" {
		return reason
	}
	return reason + ": " + cut(text)
}
