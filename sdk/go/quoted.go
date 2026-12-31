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

// quoted is text as a message quotes it: [oneLine], then [cut].
func quoted(text string) string {
	return cut(oneLine(text))
}

// valid is all of text as valid UTF-8, each byte that is none U+FFFD.
func valid(text string) string {
	return string([]rune(text))
}

// oneLine is text with each run of what is not graphic (control and format
// characters, line and paragraph separators, private-use and unassigned ones)
// as one space, at its ends too. Text that is not UTF-8 keeps its printable
// ASCII alone.
func oneLine(text string) string {
	keep := unicode.IsGraphic
	if !utf8.ValidString(text) {
		keep = func(r rune) bool { return r >= 0x20 && r <= 0x7e }
	}
	var line strings.Builder
	run := false
	for _, r := range text {
		switch {
		case keep(r):
			line.WriteRune(r)
			run = false
		case !run:
			line.WriteByte(' ')
			run = true
		}
	}
	return line.String()
}

// cut is the start of line and "..." when it is longer than [quoteLimit]
// characters, a shorter one as it is. The cut is never through a character.
func cut(line string) string {
	characters := 0
	for i := range line {
		if characters == quoteLimit {
			return line[:i] + "..."
		}
		characters++
	}
	return line
}
