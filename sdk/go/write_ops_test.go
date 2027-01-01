package xlsxgraft

import (
	"archive/zip"
	"context"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

// The op methods of a session against the real CLI: what each writes to the
// workbook, read back, and what the engine says to a zero value of an option.

// do is a build that writes what each of calls writes, and returns the first
// error.
func do(calls ...func(*WriteSession) error) func(*WriteSession) error {
	return func(session *WriteSession) error {
		for _, call := range calls {
			if err := call(session); err != nil {
				return err
			}
		}
		return nil
	}
}

// holds reports each of wanted that the zip entry name of the workbook at path
// does not hold.
func holds(t *testing.T, path, name string, wanted ...string) {
	t.Helper()
	text := entry(t, path, name)
	for _, part := range wanted {
		if !strings.Contains(text, part) {
			t.Errorf("%s has no %s: %s", name, part, text)
		}
	}
}

func TestTheOpMethodsWriteANewWorkbook(t *testing.T) {
	path := filepath.Join(t.TempDir(), "out.xlsx")

	result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), do(
		func(s *WriteSession) error { return s.AddSheet("Last", AddSheetOptions{}) },
		func(s *WriteSession) error { return s.AddSheet("Sales", AddSheetOptions{Position: new(1)}) },
		func(s *WriteSession) error { return s.AddSheet("Gone", AddSheetOptions{}) },
		func(s *WriteSession) error { return s.AddSheet("Notes", AddSheetOptions{}) },
		func(s *WriteSession) error { return s.DeleteSheet("Gone") },
		func(s *WriteSession) error { return s.RenameSheet("Notes", "Memo") },
		func(s *WriteSession) error { return s.MoveSheet("Memo", 2) },
		func(s *WriteSession) error { return s.SetSheetState("Last", VeryHidden) },
		func(s *WriteSession) error { return s.ActivateSheet("Memo") },
		func(s *WriteSession) error {
			return s.SetDefinedName("Total", "Sales!$B$2", DefinedNameOptions{Scope: new("Sales")})
		},
		func(s *WriteSession) error { return s.SetDefinedName("Total", "Sales!$B$3", DefinedNameOptions{}) },
		func(s *WriteSession) error { return s.SetDefinedName("Old", "Sales!$B$4", DefinedNameOptions{}) },
		func(s *WriteSession) error { return s.RemoveDefinedName("Old", DefinedNameOptions{}) },
		func(s *WriteSession) error {
			return s.Style("money", StyleFormat{
				Font:         map[string]any{"bold": true, "color": map[string]any{"theme": 1, "tint": 0.5}},
				Fill:         map[string]any{"pattern": "solid", "foreground": "#DDEBF7"},
				Border:       map[string]any{"bottom": map[string]any{"style": "thin"}},
				NumberFormat: new("#,##0.00"),
				Alignment:    map[string]any{"horizontal": "center"},
				Protection:   map[string]any{"locked": false},
			})
		},
		func(s *WriteSession) error { return s.Cell("Sales", "A1", "Item", CellOptions{}) },
		func(s *WriteSession) error {
			return s.Cell("Sales", "B1", Cell{Value: 12.5, Style: "money"}, CellOptions{})
		},
		func(s *WriteSession) error { return s.StyleCell("Sales", "C1", "money", StyleCellOptions{}) },
		func(s *WriteSession) error { return s.Merge("Sales", "D1:E2", MergeOptions{}) },
		func(s *WriteSession) error { return s.ColumnWidth("Sales", "B:C", 20.1) },
		func(s *WriteSession) error { return s.FreezePanes("Sales", 1, 2) },
		func(s *WriteSession) error {
			return s.ProtectSheet("Sales", ProtectOptions{
				Password: new("secret"), Salt: new("AAAAAAAAAAAAAAAAAAAAAA=="), SpinCount: new(1000), Allow: map[string]bool{"sort": true},
			})
		},
	))

	want := saved(nil, WriteOutputSheet{Name: "Sales", Added: true, FirstRow: new(1), LastRow: new(1)}, WriteOutputSheet{Name: "Memo", Added: true}, WriteOutputSheet{Name: "Last", Added: true})
	want.Value.StylesPart = &WriteOutputStylesPart{CellFormats: 2, CellFormatsAdded: 1}
	same(t, result, want)
	same(t, contents(t, path), []string{"Sales: 1[Item 12.5 <nil>]", "Memo:", "Last:"})
	book := entry(t, path, "xl/workbook.xml")
	holds(t, path, "xl/workbook.xml", `veryHidden`, `activeTab="1"`, `localSheetId="0"`, `>Sales!$B$2<`, `>Sales!$B$3<`)
	if strings.Contains(book, "Old") {
		t.Errorf("workbook.xml = %s", book)
	}
	holds(t, path, "xl/styles.xml", `numFmtId="4"`, `solid`, `FFDDEBF7`, `<bottom style="thin"`, `horizontal="center"`, `locked="0"`)
	sheet := entry(t, path, sheetPath(t, path, "Sales"))
	for _, part := range []string{`D1:E2`, `width="20.1"`, `xSplit="2"`, `ySplit="1"`, `spinCount="1000"`, `saltValue="AAAAAAAAAAAAAAAAAAAAAA=="`, `sort="0"`} {
		if !strings.Contains(sheet, part) {
			t.Errorf("the sheet has no %s: %s", part, sheet)
		}
	}
}

// sheetPath is the zip entry of the sheet name of the workbook at path, which
// [Viewer.Tree] would list too.
func sheetPath(t *testing.T, path, name string) string {
	t.Helper()
	id := between(entry(t, path, "xl/workbook.xml"), `name="`+name+`"`, `r:id="`, `"`)
	for relationship := range strings.SplitSeq(entry(t, path, "xl/_rels/workbook.xml.rels"), "<Relationship ") {
		if strings.Contains(relationship, `Id="`+id+`"`) {
			return "xl/" + strings.TrimPrefix(between(relationship, "", `Target="`, `"`), "/xl/")
		}
	}
	t.Fatalf("no relationship %q for the sheet %s", id, name)
	return ""
}

// between is the text after after and then before, up to end.
func between(text, after, before, end string) string {
	_, text, _ = strings.Cut(text, after)
	_, text, _ = strings.Cut(text, before)
	text, _, _ = strings.Cut(text, end)
	return text
}

func TestTheOpMethodsEditAWorkbook(t *testing.T) {
	dir := t.TempDir()
	in, before, out := filepath.Join(dir, "in.xlsx"), filepath.Join(dir, "before.xlsx"), filepath.Join(dir, "out.xlsx")
	writer := engineWriter(t, nil)
	open := func(from, to string, build func(*WriteSession) error) Result[*WriteOutput] {
		return written(t, func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
			return writer.Open(context.Background(), from, to, WriteOpenOptions{}, build)
		}, build)
	}
	bold := func(s *WriteSession) error {
		return s.Style("bold", StyleFormat{Font: map[string]any{"bold": true}})
	}
	written(t, createTo(writer, in, WriteCreateOptions{}), do(
		bold,
		func(s *WriteSession) error { return s.AddSheet("S", AddSheetOptions{}) },
		func(s *WriteSession) error { return s.Cell("S", "A1", 1, CellOptions{}) },
		func(s *WriteSession) error { return s.Cell("S", "B1", Cell{Value: "x", Style: "bold"}, CellOptions{}) },
		func(s *WriteSession) error { return s.Cell("S", "A3", "a", CellOptions{}) },
		func(s *WriteSession) error { return s.Cell("S", "B3", "b", CellOptions{}) },
		func(s *WriteSession) error { return s.Merge("S", "D1:E1", MergeOptions{}) },
		func(s *WriteSession) error { return s.ColumnWidth("S", "C", 33) },
		func(s *WriteSession) error { return s.ProtectSheet("S", ProtectOptions{}) },
	))

	first := open(in, before, do(
		func(s *WriteSession) error { return s.RowHeight("s", 1, 44) },
		func(s *WriteSession) error { return s.RowHeight("S", 3, 0) },
	))
	want := saved(nil, WriteOutputSheet{Name: "S"})
	want.Value.StylesPart.CellFormats = 2
	same(t, first, want)
	holds(t, before, sheetPath(t, before, "S"), `ht="44"`, `ht="0"`, `width="33"`, `D1:E1`, `<sheetProtection`)

	second := open(before, out, do(
		func(s *WriteSession) error {
			return s.Style("italic", StyleFormat{Font: map[string]any{"italic": true}, NumberFormat: new("0.0")})
		},
		func(s *WriteSession) error { return s.Cell("S", "A1", 2, CellOptions{Style: new("italic")}) },
		func(s *WriteSession) error {
			return s.StyleCell("S", "B1", "italic", StyleCellOptions{ReplaceFormat: true})
		},
		func(s *WriteSession) error { return s.Merge("S", "A3:B3", MergeOptions{ClearValues: true}) },
		func(s *WriteSession) error { return s.Unmerge("S", "D1:E1") },
		func(s *WriteSession) error { return s.ResetColumnWidth("S", "C") },
		func(s *WriteSession) error { return s.ResetRowHeight("S", 1) },
		func(s *WriteSession) error { return s.UnprotectSheet("S") },
	))

	if !second.Success {
		t.Fatalf("result = %s", shown(second))
	}
	same(t, contents(t, out), []string{"S: 1[2 x] 3[a <nil>]"})
	holds(t, out, sheetPath(t, out, "S"), `ht="0"`, `A3:B3`)
	for _, gone := range []string{`ht="44"`, `width="33"`, `D1:E1`, `<sheetProtection`} {
		if sheet := entry(t, out, sheetPath(t, out, "S")); strings.Contains(sheet, gone) {
			t.Errorf("the sheet still has %s: %s", gone, sheet)
		}
	}
	// B1 was bold: its format is replaced, not laid over.
	same(t, second.Value.StylesPart.CellFormatsAdded, 1)
}

func TestAZeroValueOfAnOptionIsSentAndTheEngineRefusesIt(t *testing.T) {
	for name, tc := range map[string]struct {
		call            func(*WriteSession) error
		reason, pointer string
	}{
		"Position 0": {func(s *WriteSession) error { return s.AddSheet("B", AddSheetOptions{Position: new(0)}) }, "position_from_one", "/position"},
		"Scope of a set": {func(s *WriteSession) error {
			return s.SetDefinedName("N", "A!$A$1", DefinedNameOptions{Scope: new("")})
		}, "sheet_missing", "/scope"},
		"Scope of a remove": {func(s *WriteSession) error { return s.RemoveDefinedName("N", DefinedNameOptions{Scope: new("")}) }, "sheet_missing", "/scope"},
		"Password":          {func(s *WriteSession) error { return s.ProtectSheet("A", ProtectOptions{Password: new("")}) }, "out_of_range", "/password"},
		"Salt": {func(s *WriteSession) error {
			return s.ProtectSheet("A", ProtectOptions{Password: new("p"), Salt: new("")})
		}, "not_salt", "/salt"},
		"SpinCount": {func(s *WriteSession) error {
			return s.ProtectSheet("A", ProtectOptions{Password: new("p"), SpinCount: new(0)})
		}, "out_of_range", "/spinCount"},
		"NumberFormat":         {func(s *WriteSession) error { return s.Style("s", StyleFormat{NumberFormat: new("")}) }, "out_of_range", "/numberFormat"},
		"Fill {}":              {func(s *WriteSession) error { return s.Style("s", StyleFormat{Fill: map[string]any{}}) }, "required", "/fill"},
		"CellOptions.Style":    {func(s *WriteSession) error { return s.Cell("A", "A1", 1, CellOptions{Style: new("")}) }, "style_undeclared", "/style"},
		"Cell without a Style": {func(s *WriteSession) error { return s.Cell("A", "A1", Cell{Value: 1}, CellOptions{}) }, "style_undeclared", "/style"},
		"StyleCell":            {func(s *WriteSession) error { return s.StyleCell("A", "A1", "", StyleCellOptions{}) }, "style_undeclared", "/style"},
		"Formula.Array": {func(s *WriteSession) error {
			return s.Cell("A", "A1", Formula{Text: "B1", Array: new("")}, CellOptions{})
		}, "not_range", "/array"},
		"Formula.Style": {func(s *WriteSession) error {
			return s.Cell("A", "A1", Formula{Text: "B1", Style: new("")}, CellOptions{})
		}, "style_undeclared", "/style"},
	} {
		t.Run(name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "out.xlsx")

			result := written(t, createTo(engineWriter(t, nil), path, WriteCreateOptions{}), func(session *WriteSession) error {
				if err := session.AddSheet("A", AddSheetOptions{}); err != nil {
					return err
				}
				err := tc.call(session)
				if !session.Stopped() {
					t.Error("not stopped")
				}
				return err
			})

			same(t, result.Success, false)
			same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 1}})
			if len(result.Diagnostics) != 1 {
				t.Fatalf("result = %s", shown(result))
			}
			d := result.Diagnostics[0]
			same(t, []any{d.Args["reason"], d.Location["pointer"]}, []any{tc.reason, tc.pointer})
			same(t, entries(t, filepath.Dir(path)), []string(nil))
		})
	}
}

func TestTheEngineRefusesWhatTheMethodsSayItDoes(t *testing.T) {
	dir := t.TempDir()
	in := filepath.Join(dir, "in.xlsx")
	writer := engineWriter(t, nil)
	written(t, createTo(writer, in, WriteCreateOptions{}), do(
		func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
		func(s *WriteSession) error {
			return s.Cell("A", "A1", Formula{Text: "B1:B2", Array: new("A1:A2")}, CellOptions{})
		},
	))
	add := func(s *WriteSession) error { return s.AddSheet("S", AddSheetOptions{}) }
	declare := func(s *WriteSession) error { return s.Style("s", StyleFormat{NumberFormat: new("0.0")}) }
	for name, tc := range map[string]struct {
		// from is the workbook that is opened, "" for a new one.
		from   string
		calls  []func(*WriteSession) error
		reason string
	}{
		"Cell before AddSheet":                    {"", []func(*WriteSession) error{declare, func(s *WriteSession) error { return s.Cell("S", "A1", 1, CellOptions{}) }}, "no_sheet_added"},
		"SetDefinedName before AddSheet":          {"", []func(*WriteSession) error{declare, func(s *WriteSession) error { return s.SetDefinedName("N", "1", DefinedNameOptions{}) }}, "no_sheet_added"},
		"the first AddSheet at 2":                 {"", []func(*WriteSession) error{func(s *WriteSession) error { return s.AddSheet("S", AddSheetOptions{Position: new(2)}) }}, "position_out_of_range"},
		"AddSheet past the end":                   {"", []func(*WriteSession) error{add, func(s *WriteSession) error { return s.AddSheet("T", AddSheetOptions{Position: new(3)}) }}, "position_out_of_range"},
		"MoveSheet past the last":                 {"", []func(*WriteSession) error{add, func(s *WriteSession) error { return s.MoveSheet("S", 2) }}, "position_out_of_range"},
		"SetSheetState of the only visible sheet": {"", []func(*WriteSession) error{add, func(s *WriteSession) error { return s.SetSheetState("S", Hidden) }}, "last_visible_sheet"},
		"Style twice":                             {"", []func(*WriteSession) error{declare, declare}, "style_name_taken"},
		"ColumnWidth past 255":                    {"", []func(*WriteSession) error{add, func(s *WriteSession) error { return s.ColumnWidth("S", "B", 255.5) }}, "out_of_range"},
		"RowHeight past 409":                      {in, []func(*WriteSession) error{func(s *WriteSession) error { return s.RowHeight("A", 1, 409.5) }}, "out_of_range"},
		"RowHeight of an added sheet":             {"", []func(*WriteSession) error{add, func(s *WriteSession) error { return s.RowHeight("S", 1, 20) }}, "row_height_on_added_sheet"},
		"FreezePanes of -1":                       {"", []func(*WriteSession) error{add, func(s *WriteSession) error { return s.FreezePanes("S", -1, 0) }}, "wrong_type"},
		"ProtectSheet with 256 characters": {"", []func(*WriteSession) error{add, func(s *WriteSession) error {
			return s.ProtectSheet("S", ProtectOptions{Password: new(strings.Repeat("a", 256))})
		}}, "out_of_range"},
		"ProtectSheet with a SpinCount past 10000000": {"", []func(*WriteSession) error{add, func(s *WriteSession) error {
			return s.ProtectSheet("S", ProtectOptions{Password: new("p"), SpinCount: new(10_000_001)})
		}}, "out_of_range"},
		"Cell inside an array formula":  {in, []func(*WriteSession) error{func(s *WriteSession) error { return s.Cell("A", "A2", 1, CellOptions{}) }}, "cell_in_formula"},
		"Cell in the header of a table": {"../../fixtures/table.xlsx", []func(*WriteSession) error{func(s *WriteSession) error { return s.Cell("Data", "A1", "x", CellOptions{}) }}, "table_header"},
	} {
		run := createBytes(writer, WriteCreateOptions{})
		if tc.from != "" {
			run = func(build func(*WriteSession) error) (Result[*WriteOutput], error) {
				return writer.Open(context.Background(), tc.from, filepath.Join(dir, "out.xlsx"), WriteOpenOptions{}, build)
			}
		}
		stop := &WriteOutputStop{Call: len(tc.calls) - 1}
		if tc.reason == "cell_in_formula" {
			// Found when the session ends, not at the send of the op.
			stop = nil
		}
		result := written(t, run, do(tc.calls...))
		if result.Success || len(result.Diagnostics) != 1 || result.Diagnostics[0].Args["reason"] != tc.reason || !reflect.DeepEqual(result.Value.Stop, stop) {
			t.Errorf("%s: result = %s", name, shown(result))
		}
	}
}

// partTexts are the texts of the zip entries of the workbook at path, by name.
func partTexts(t *testing.T, path string) map[string]string {
	t.Helper()
	archive, err := zip.OpenReader(path)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = archive.Close() }()
	texts := map[string]string{}
	for _, file := range archive.File {
		texts[file.Name] = entry(t, path, file.Name)
	}
	return texts
}

func TestAnEmptyDefaultAndAnEmptyAllowAreTakenAsOnesLeftOut(t *testing.T) {
	writer := engineWriter(t, nil)
	workbook := func(options WriteCreateOptions, protect ProtectOptions) map[string]string {
		result := written(t, createBytes(writer, options), do(
			func(s *WriteSession) error { return s.AddSheet("A", AddSheetOptions{}) },
			func(s *WriteSession) error { return s.ProtectSheet("A", protect) },
		))
		if !result.Success {
			t.Fatalf("result = %s", shown(result))
		}
		path := filepath.Join(t.TempDir(), "out.xlsx")
		if err := os.WriteFile(path, result.Value.Workbook, 0o600); err != nil {
			t.Fatal(err)
		}
		return partTexts(t, path)
	}

	without := workbook(WriteCreateOptions{}, ProtectOptions{})
	with := workbook(WriteCreateOptions{Default: map[string]any{}}, ProtectOptions{Allow: map[string]bool{}})

	for name, part := range with {
		if part != without[name] {
			t.Errorf("%s: %s\nwithout: %s", name, part, without[name])
		}
	}
}

func TestAnArgumentThatIsNoJSONIsAnErrorThatNamesTheCallAndThePlace(t *testing.T) {
	bad := "\xff"
	long := strings.Repeat("é", 300)
	utf8 := "a string that is not UTF-8"
	for want, call := range map[string]func(*WriteSession) error{
		`AddSheet(" "): name: ` + utf8:           func(s *WriteSession) error { return s.AddSheet(bad, AddSheetOptions{}) },
		`RenameSheet("A"): name: ` + utf8:        func(s *WriteSession) error { return s.RenameSheet("A", bad) },
		`DeleteSheet("a b "): sheet: ` + utf8:    func(s *WriteSession) error { return s.DeleteSheet("a\nb" + bad) },
		`MoveSheet(" "): sheet: ` + utf8:         func(s *WriteSession) error { return s.MoveSheet(bad, 1) },
		`SetSheetState("A"): state: ` + utf8:     func(s *WriteSession) error { return s.SetSheetState("A", SheetState(bad)) },
		`ActivateSheet(" "): sheet: ` + utf8:     func(s *WriteSession) error { return s.ActivateSheet(bad) },
		`SetDefinedName("N"): formula: ` + utf8:  func(s *WriteSession) error { return s.SetDefinedName("N", bad, DefinedNameOptions{}) },
		`RemoveDefinedName("N"): scope: ` + utf8: func(s *WriteSession) error { return s.RemoveDefinedName("N", DefinedNameOptions{Scope: &bad}) },
		`Style("N"): font.size: NaN is not a number JSON has`: func(s *WriteSession) error {
			return s.Style("N", StyleFormat{Font: map[string]any{"size": math.NaN()}})
		},
		`StyleCell("A", "B2"): style: ` + utf8:                       func(s *WriteSession) error { return s.StyleCell("A", "B2", bad, StyleCellOptions{}) },
		`Merge("A", " "): cells: ` + utf8:                            func(s *WriteSession) error { return s.Merge("A", bad, MergeOptions{}) },
		`Unmerge("A", " "): cells: ` + utf8:                          func(s *WriteSession) error { return s.Unmerge("A", bad) },
		`ColumnWidth("A", "B"): width: NaN is not a number JSON has`: func(s *WriteSession) error { return s.ColumnWidth("A", "B", math.NaN()) },
		`ResetColumnWidth("A", " "): columns: ` + utf8:               func(s *WriteSession) error { return s.ResetColumnWidth("A", bad) },
		`RowHeight("A", 4): height: +Inf is not a number JSON has`:   func(s *WriteSession) error { return s.RowHeight("A", 4, math.Inf(1)) },
		`ResetRowHeight(" ", 5): sheet: ` + utf8:                     func(s *WriteSession) error { return s.ResetRowHeight(bad, 5) },
		`FreezePanes(" "): sheet: ` + utf8:                           func(s *WriteSession) error { return s.FreezePanes(bad, 1, 1) },
		`ProtectSheet("A"): allow: a key that is not UTF-8: "sort "`: func(s *WriteSession) error {
			return s.ProtectSheet("A", ProtectOptions{Allow: map[string]bool{"sort" + bad: true}})
		},
		`AutoFilter("A", " "): cells: ` + utf8:  func(s *WriteSession) error { return s.AutoFilter("A", bad) },
		`RemoveAutoFilter(" "): sheet: ` + utf8: func(s *WriteSession) error { return s.RemoveAutoFilter(bad) },
		`AddTable("A", "T", "A1"): columns[1]: ` + utf8: func(s *WriteSession) error {
			return s.AddTable("A", "T", "A1", []string{"a", bad}, TableOptions{})
		},
		`Hyperlink("A", " "): cells: ` + utf8: func(s *WriteSession) error { return s.Hyperlink("A", bad, HyperlinkOptions{}) },
		`Hyperlink("A", "A1"): target.range: ` + utf8: func(s *WriteSession) error {
			return s.Hyperlink("A", "A1", HyperlinkOptions{Target: &HyperlinkTarget{Sheet: "A", Range: &bad}})
		},
		`Note("A", "B2"): text: ` + utf8:                                    func(s *WriteSession) error { return s.Note("A", "B2", bad, NoteOptions{}) },
		`UnprotectSheet(" "): sheet: ` + utf8:                               func(s *WriteSession) error { return s.UnprotectSheet(bad) },
		`Merge("` + strings.Repeat("é", 200) + `...", " "): cells: ` + utf8: func(s *WriteSession) error { return s.Merge(long, bad, MergeOptions{}) },
		// A key of the caller's keeps its name.
		`Style("N"): font.range: NaN is not a number JSON has`: func(s *WriteSession) error {
			return s.Style("N", StyleFormat{Font: map[string]any{"range": math.NaN()}})
		},
	} {
		var first, second error
		result, err := createBytes(engineWriter(t, nil), WriteCreateOptions{})(func(session *WriteSession) error {
			if err := session.AddSheet("A", AddSheetOptions{}); err != nil {
				t.Error(err)
			}
			first = call(session)
			second = session.AddSheet("B", AddSheetOptions{})
			return nil
		})

		if first == nil || first.Error() != "xlsxgraft: call 1: "+want {
			t.Errorf("got  %v\nwant %s", first, want)
		}
		if first == nil || second != first || err != first {
			t.Errorf("%s: the next op gave %v, and the session %v", want, second, err)
		}
		same(t, result, Result[*WriteOutput]{})
	}
}

func TestAnOpMethodSendsNothingOnceTheSessionStoppedOrIsClosed(t *testing.T) {
	var kept *WriteSession
	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), func(session *WriteSession) error {
		kept = session
		if err := session.AddSheet("", AddSheetOptions{}); err != nil || !session.Stopped() {
			t.Errorf("error %v, or not stopped", err)
		}
		for _, tc := range methodLines {
			if err := tc.call(session); err != nil {
				t.Errorf("%s of a stopped session = %v", tc.method, err)
			}
		}
		return nil
	})

	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 0}})
	for _, tc := range methodLines {
		if err := tc.call(kept); err != ErrSessionClosed {
			t.Errorf("%s after build = %v", tc.method, err)
		}
	}
}

func TestTheStopNamesTheCallOfAnOpMethod(t *testing.T) {
	result := written(t, createBytes(engineWriter(t, nil), WriteCreateOptions{}), func(session *WriteSession) error {
		for i := range 3 {
			if err := session.AddSheet(fmt.Sprintf("S%d", i%2), AddSheetOptions{}); err != nil {
				return err
			}
		}
		return nil
	})

	same(t, result.Value, &WriteOutput{Stop: &WriteOutputStop{Call: 2}})
}
