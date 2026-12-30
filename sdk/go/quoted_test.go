package xlsxgraft

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"strings"
	"testing"
	"testing/quick"
	"unicode"
	"unicode/utf8"
)

func TestQuoted(t *testing.T) {
	x := func(n int) string { return strings.Repeat("x", n) }
	for _, c := range []struct{ text, want string }{
		{"", ""},
		{" Sales ", " Sales "},
		{"\nSales\n", " Sales "},
		{"a\nb", "a b"},
		{"a\r\n\tb\u202ec\u200dd\ue000e\U000E0001f\u2028g\u2029h", "a b c d e f g h"},
		{"a \n b", "a   b"},
		{"\u3000é表😀\u00a0", "\u3000é表😀\u00a0"},
		{"\n", " "},
		{"\xff", " "},
		{"key\xff", "key "},
		{"é\xffa\x00", " a "},
		{"a  \xffb\x7f", "a   b "},
		{"a\u0378b", "a b"}, // unassigned
		{x(200), x(200)},
		{x(201), x(200) + "..."},
		{strings.Repeat("表", 201), strings.Repeat("表", 200) + "..."},
		{x(199) + "😀", x(199) + "😀"},
		{x(199) + "😀y", x(199) + "😀..."},
		{" " + x(199) + " ", " " + x(199) + "..."},
		// The runs become a space each before the cut.
		{strings.Repeat("\n", 300) + "y", " y"},
	} {
		if got := quoted(c.text); got != c.want {
			t.Errorf("quoted(%q) = %q, want %q", c.text, got, c.want)
		}
	}
}

func TestQuotedIsOneShortLine(t *testing.T) {
	pieces := []string{"a", " ", "é", "表", "😀", "\n", "\u202e", "\u2028", "\u2029", "\x00", "\xff"}
	property := func(picks []byte, repeat uint8) bool {
		var built strings.Builder
		for _, pick := range picks {
			built.WriteString(pieces[int(pick)%len(pieces)])
		}
		text := strings.Repeat(built.String(), int(repeat)%20)
		got := quoted(text)
		plain := utf8.ValidString(text) && utf8.RuneCountInString(text) <= 200 &&
			strings.IndexFunc(text, func(r rune) bool { return !unicode.IsGraphic(r) }) < 0
		return utf8.ValidString(got) && utf8.RuneCountInString(got) <= 203 &&
			strings.IndexFunc(got, func(r rune) bool { return !unicode.IsGraphic(r) }) < 0 &&
			(!plain || got == text)
	}
	if err := quick.Check(property, &quick.Config{MaxCount: 2000}); err != nil {
		t.Error(err)
	}
}

func TestQuotingTrimsTheOutputBeforeTheCut(t *testing.T) {
	x := strings.Repeat("x", 200)
	for output, want := range map[string]string{
		" " + x + "x":     "r: " + x + "...",
		"\n " + x + " \n": "r: " + x,
		" \n\t ":          "r",
		"\xff":            "r",
	} {
		if got := quoting("r", output); got != want {
			t.Errorf("quoting(%q) = %q, want %q", output, got, want)
		}
	}
}

// Each place that quotes a text of the caller's, through what the caller calls.
func TestTheErrorOfACallQuotesTheCallersTextAsOneShortLine(t *testing.T) {
	x := strings.Repeat("x", 199)
	nan := math.NaN()
	long := struct{ AFieldWhoseNameIsSoLongThatTheTypeOfTheStructIsLongerThanTheLimitOfAQuotedTextInCharactersAndSoItIsCutSomewhereInTheMiddleOfTheNameWhichGoesOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOn int }{}
	head := fmt.Sprintf("%T", long)[:200] + "..."
	for want, call := range map[string]func(*WriteSession) error{
		`Cell(" Sales ", "A1"): value: NaN is not a number JSON has`:   func(s *WriteSession) error { return s.Cell("\nSales\n", "A1", nan, CellOptions{}) },
		`Cell(" Sales ", " A1 "): value: NaN is not a number JSON has`: func(s *WriteSession) error { return s.Cell(" Sales ", " A1 ", nan, CellOptions{}) },
		`Cell("` + x + `x", "` + x + `😀"): value: NaN is not a number JSON has`: func(s *WriteSession) error {
			return s.Cell(x+"x", x+"😀", nan, CellOptions{})
		},
		`Cell("` + x + `😀...", "a b"): value: NaN is not a number JSON has`: func(s *WriteSession) error {
			return s.Cell(x+"😀y", "a\nb", nan, CellOptions{})
		},
		`RawOp:  a b : NaN is not a number JSON has`: func(s *WriteSession) error {
			return s.RawOp(map[string]any{"\na\nb\n": nan})
		},
		`RawOp: ` + strings.Repeat("表", 200) + `...: NaN is not a number JSON has`: func(s *WriteSession) error {
			return s.RawOp(map[string]any{strings.Repeat("表", 201): nan})
		},
		`RawOp: v: the json.Number " ` + x + `..." is not a number JSON has`: func(s *WriteSession) error {
			return s.RawOp(map[string]any{"v": json.Number("\n" + x + "x")})
		},
		`RawOp: a key that is not UTF-8: " k "`: func(s *WriteSession) error {
			return s.RawOp(map[string]any{"\xffk\xff": 1})
		},
		`RawOp: v: the type ` + head + ` is not written as JSON: give nil, a string, a bool, an integer, a finite float, a json.Number, a map[string]any or a []any`: func(s *WriteSession) error {
			return s.RawOp(map[string]any{"v": long})
		},
		`Cell("A", "A1"): a ` + head + ` is no cell value: WriteSession.Cell lists the types of one, and a value of another type is not converted`: func(s *WriteSession) error {
			return s.Cell("A", "A1", long, CellOptions{})
		},
	} {
		var got error
		_, _ = createBytes(engineWriter(t, nil), WriteCreateOptions{})(func(session *WriteSession) error {
			got = call(session)
			return nil
		})
		if got == nil || got.Error() != "xlsxgraft: call 0: "+want {
			t.Errorf("got  %v\nwant %s", got, "xlsxgraft: call 0: "+want)
		}
	}
}

// json.Marshal's error quotes the whole of a json.Number that is none.
func TestTheErrorOfAPolicyQuotesMarshalsAsOneShortLine(t *testing.T) {
	policy := map[string]any{"maxSheets": json.Number(strings.Repeat("9", 300) + "x")}
	_, cause := json.Marshal(policy)
	want := "xlsxgraft: the policy cannot be written as JSON: " + string([]rune(cause.Error())[:200]) + "..."
	for name, construct := range map[string]func() error{
		"NewWriter": func() error {
			_, err := NewWriter(policy, WithCLI(engineCLI(t)))
			return err
		},
		"NewVerifier": func() error {
			_, err := NewVerifier(policy, WithCLI(engineCLI(t)))
			return err
		},
	} {
		err := construct()
		if err == nil || err.Error() != want {
			t.Errorf("%s: got  %v\nwant %s", name, err, want)
			continue
		}
		if wrapped := errors.Unwrap(err); wrapped == nil || wrapped.Error() != cause.Error() {
			t.Errorf("%s: the cause is lost: %#v", name, err)
		}
	}
}
