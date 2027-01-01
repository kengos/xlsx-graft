package xlsxgraft

import (
	"path/filepath"
	"strings"
	"testing"
)

// The op methods for tables, filters, links and notes against the real CLI: the
// parts of the workbook saved, and the result of a call the engine refuses.

func TestTheTableAndLinkMethodsWriteTheirPartsAndRemoveAutoFilterRemovesTheFilter(t *testing.T) {
	writer := engineWriter(t, nil)
	dir := t.TempDir()
	path, edited := filepath.Join(dir, "out.xlsx"), filepath.Join(dir, "edited.xlsx")

	result := written(t, createTo(writer, path, WriteCreateOptions{}), do(
		func(s *WriteSession) error { return s.AddSheet("S", AddSheetOptions{}) },
		func(s *WriteSession) error { return s.AddSheet("My Data", AddSheetOptions{}) },
		func(s *WriteSession) error {
			return s.SetDefinedName("Total", "'My Data'!$B$2", DefinedNameOptions{})
		},
		func(s *WriteSession) error {
			return s.AddTable("S", "Sales", "A1", []string{"Item", "Amount"}, TableOptions{})
		},
		func(s *WriteSession) error { return s.Rows("S", RowsOf([]any{"tea", 3}), RowsOptions{}) },
		func(s *WriteSession) error {
			return s.Hyperlink("S", "A2", HyperlinkOptions{URL: new("https://example.com/guide")})
		},
		func(s *WriteSession) error {
			return s.Hyperlink("S", "D3:E3", HyperlinkOptions{Target: &HyperlinkTarget{Sheet: "My Data", Range: new("B2")}})
		},
		func(s *WriteSession) error {
			return s.Hyperlink("S", "D4", HyperlinkOptions{DefinedName: new("Total")})
		},
		func(s *WriteSession) error { return s.Note("S", "B2", "Check", NoteOptions{Author: new("Kim")}) },
		func(s *WriteSession) error { return s.AddSheet("F", AddSheetOptions{}) },
		func(s *WriteSession) error {
			return s.Rows("F", RowsOf([]any{"a", "b"}, []any{1, 2}), RowsOptions{})
		},
		func(s *WriteSession) error { return s.AutoFilter("F", "A1:B2") },
	))

	if !result.Success {
		t.Fatalf("result = %s", shown(result))
	}
	holds(t, path, "xl/tables/table1.xml", `name="Sales"`)
	holds(t, path, "xl/comments1.xml", `Check`, `Kim`)
	first := sheetPath(t, path, "S")
	holds(t, path, first, `<hyperlink ref="A2"`, `<hyperlink ref="D3:E3" location="'My Data'!B2"`, `<hyperlink ref="D4" location="Total"`)
	holds(t, path, strings.Replace(first, "worksheets/", "worksheets/_rels/", 1)+".rels", `Target="https://example.com/guide"`)
	holds(t, path, sheetPath(t, path, "F"), `<autoFilter ref="A1:B2"`)

	result = written(t, func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
		return writer.Open(t.Context(), path, edited, WriteOpenOptions{}, build)
	}, do(func(s *WriteSession) error { return s.RemoveAutoFilter("F") }))

	if !result.Success {
		t.Fatalf("result = %s", shown(result))
	}
	if sheet := entry(t, edited, sheetPath(t, edited, "F")); strings.Contains(sheet, "<autoFilter") {
		t.Errorf("the filter is still there: %s", sheet)
	}
}

func TestTheEngineRefusesWhatTheTableAndLinkMethodsGiveIt(t *testing.T) {
	for name, tc := range map[string]struct {
		call                  func(*WriteSession) error
		reason, hint, pointer string
	}{
		"a link with no destination": {func(s *WriteSession) error { return s.Hyperlink("S", "A1", HyperlinkOptions{}) }, "required", "url", ""},
		"a table with no column":     {func(s *WriteSession) error { return s.AddTable("S", "T", "A1", nil, TableOptions{}) }, "out_of_range", "", "/columns"},
		"a table style that is not one": {func(s *WriteSession) error {
			return s.AddTable("S", "T", "A1", []string{"a"}, TableOptions{TableStyle: new("None")})
		}, "unknown_value", "", "/tableStyle"},
	} {
		result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), do(
			func(s *WriteSession) error { return s.AddSheet("S", AddSheetOptions{}) },
			tc.call,
		))

		if result.Success || len(result.Diagnostics) != 1 || result.Value == nil || result.Value.Stop == nil || result.Value.Stop.Call != 1 {
			t.Errorf("%s: result = %s", name, shown(result))
			continue
		}
		d := result.Diagnostics[0]
		got := []any{d.Code, d.Args["reason"], d.Location["pointer"]}
		same(t, got, []any{"op_invalid", tc.reason, tc.pointer})
		if tc.hint != "" {
			same(t, d.Args["hint"], any(tc.hint))
		}
	}
}
