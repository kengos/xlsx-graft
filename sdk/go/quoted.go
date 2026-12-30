package xlsxgraft

import (
	"strings"
	"unicode"
	"unicode/utf8"
)

// How a message quotes text this package did not write (docs/sdk.md § Text a
// message quotes).

// quoteLimit is how much of a text a message quotes, in characters.
const quoteLimit = 200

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
