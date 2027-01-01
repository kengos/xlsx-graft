package xlsxgraft

import (
	"encoding/json"
	"maps"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
	"time"
	"unicode"
)

// The op methods against the engine's own JSON Schema of the ops
// (engine/reference/pages/write-ops-schema.json): each op and each key has a
// method that writes it, and each key that may be left out has a field that
// can say so (docs/sdk.md § Writing in an SDK).

// sent are the lines of ops that build writes, seen by a CLI that takes them
// all. The first op, `save` and the blank lines are left out.
func sent(t *testing.T, build func(*WriteSession) error) []string {
	t.Helper()
	file := filepath.Join(t.TempDir(), "stdin")
	written(t, createTo(fakeWriter(t, nil, "cat > '"+file+"'; "+lines(savedNothing)), "out.xlsx", WriteCreateOptions{}), build)
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	var ops []string
	for line := range strings.Lines(string(data)) {
		if line = strings.TrimSpace(line); line != "" {
			ops = append(ops, line)
		}
	}
	if len(ops) < 2 || ops[0] != `{"op":"create"}` || ops[len(ops)-1] != `{"op":"save"}` {
		t.Fatalf("sent %q", ops)
	}
	return ops[1 : len(ops)-1]
}

// methodLines are calls of each op method and the line each writes: with no
// option given, with every one, and with every kind of value of a cell (those
// of a cell in a row are in write_rows_lines_test.go).
var methodLines = []struct {
	method string
	call   func(*WriteSession) error
	line   string
}{
	{"AddSheet", func(s *WriteSession) error { return s.AddSheet("S", AddSheetOptions{}) }, `{"name":"S","op":"addSheet"}`},
	{"AddSheet", func(s *WriteSession) error { return s.AddSheet("", AddSheetOptions{Position: new(0)}) }, `{"name":"","op":"addSheet","position":0}`},
	{"RenameSheet", func(s *WriteSession) error { return s.RenameSheet("S", "") }, `{"name":"","op":"renameSheet","sheet":"S"}`},
	{"DeleteSheet", func(s *WriteSession) error { return s.DeleteSheet("S") }, `{"op":"deleteSheet","sheet":"S"}`},
	{"MoveSheet", func(s *WriteSession) error { return s.MoveSheet("S", 0) }, `{"op":"moveSheet","position":0,"sheet":"S"}`},
	{"SetSheetState", func(s *WriteSession) error { return s.SetSheetState("S", VeryHidden) }, `{"op":"setSheetState","sheet":"S","state":"veryHidden"}`},
	{"SetSheetState", func(s *WriteSession) error { return s.SetSheetState("S", "") }, `{"op":"setSheetState","sheet":"S","state":""}`},
	{"ActivateSheet", func(s *WriteSession) error { return s.ActivateSheet("S") }, `{"op":"activateSheet","sheet":"S"}`},
	{"SetDefinedName", func(s *WriteSession) error { return s.SetDefinedName("N", "S!$A$1", DefinedNameOptions{}) }, `{"formula":"S!$A$1","name":"N","op":"setDefinedName"}`},
	{"SetDefinedName", func(s *WriteSession) error { return s.SetDefinedName("N", "", DefinedNameOptions{Scope: new("")}) }, `{"formula":"","name":"N","op":"setDefinedName","scope":""}`},
	{"RemoveDefinedName", func(s *WriteSession) error { return s.RemoveDefinedName("N", DefinedNameOptions{}) }, `{"name":"N","op":"removeDefinedName"}`},
	{"RemoveDefinedName", func(s *WriteSession) error { return s.RemoveDefinedName("N", DefinedNameOptions{Scope: new("S")}) }, `{"name":"N","op":"removeDefinedName","scope":"S"}`},
	{"Style", func(s *WriteSession) error { return s.Style("N", StyleFormat{}) }, `{"name":"N","op":"style"}`},
	{"Style", func(s *WriteSession) error {
		return s.Style("N", StyleFormat{
			Font: map[string]any{}, Fill: map[string]any{"pattern": "solid"}, Border: map[string]any{"diagonalUp": false},
			NumberFormat: new(""), Alignment: map[string]any{"indent": 0}, Protection: map[string]any{"locked": nil},
		})
	}, `{"alignment":{"indent":0},"border":{"diagonalUp":false},"fill":{"pattern":"solid"},"font":{},"name":"N","numberFormat":"","op":"style","protection":{"locked":null}}`},
	{"Cell", func(s *WriteSession) error { return s.Cell("S", "A1", nil, CellOptions{}) }, `{"at":"A1","op":"cell","sheet":"S","value":null}`},
	{"Cell", func(s *WriteSession) error {
		return s.Cell("S", "A1", "a", CellOptions{Style: new(""), ReplaceFormat: true})
	}, `{"at":"A1","op":"cell","replaceFormat":true,"sheet":"S","style":"","value":"a"}`},
	{"Cell", func(s *WriteSession) error { return s.Cell("S", "A1", Text("a"), CellOptions{}) }, `{"at":"A1","op":"cell","sheet":"S","string":"a"}`},
	{"Cell", func(s *WriteSession) error { return s.Cell("S", "A1", Date{1, 2, 3}, CellOptions{}) }, `{"at":"A1","date":"0001-02-03","op":"cell","sheet":"S"}`},
	{"Cell", func(s *WriteSession) error { return s.Cell("S", "A1", TimeOfDay{1, 2, 3, 4}, CellOptions{}) }, `{"at":"A1","op":"cell","sheet":"S","time":"01:02:03.004"}`},
	{"Cell", func(s *WriteSession) error {
		return s.Cell("S", "A1", time.Date(2024, 1, 31, 8, 30, 0, 999_999, time.FixedZone("", 9*60*60)), CellOptions{})
	}, `{"at":"A1","datetime":"2024-01-31T08:30:00.000","op":"cell","sheet":"S"}`},
	{"Cell", func(s *WriteSession) error {
		return s.Cell("S", "A1", 100*time.Hour+2003*time.Millisecond, CellOptions{})
	}, `{"at":"A1","duration":"100:00:02.003","op":"cell","sheet":"S"}`},
	{"Cell", func(s *WriteSession) error { return s.Cell("S", "A1", -61*time.Second-time.Microsecond, CellOptions{}) }, `{"at":"A1","duration":"-0:01:01.000","op":"cell","sheet":"S"}`},
	{"Cell", func(s *WriteSession) error { return s.Cell("S", "A1", CellError{"#N/A"}, CellOptions{}) }, `{"at":"A1","error":"#N/A","op":"cell","sheet":"S"}`},
	{"Cell", func(s *WriteSession) error {
		return s.Cell("S", "A1", Cell{Value: false}, CellOptions{ReplaceFormat: true})
	}, `{"at":"A1","op":"cell","replaceFormat":true,"sheet":"S","style":"","value":false}`},
	{"Cell", func(s *WriteSession) error {
		return s.Cell("S", "A1", Formula{Text: "B1"}, CellOptions{Style: new("x")})
	}, `{"at":"A1","formula":"B1","op":"cell","sheet":"S","style":"x"}`},
	{"Cell", func(s *WriteSession) error {
		return s.Cell("S", "A1", Formula{Text: "B1", Result: false, Array: new(""), Style: new("")}, CellOptions{})
	}, `{"array":"","at":"A1","formula":"B1","op":"cell","result":false,"sheet":"S","style":""}`},
	{"Cell", func(s *WriteSession) error { return s.Cell("S", "A1", Formula{Text: "B1", Result: ""}, CellOptions{}) }, `{"at":"A1","formula":"B1","op":"cell","result":"","sheet":"S"}`},
	{"Cell", func(s *WriteSession) error {
		return s.Cell("S", "A1", map[string]any{"number": 1.5, "bool": true, "noSuch": []any{}, "replaceFormat": false}, CellOptions{})
	}, `{"at":"A1","bool":true,"noSuch":[],"number":1.5,"op":"cell","replaceFormat":false,"sheet":"S"}`},
	{"Cell", func(s *WriteSession) error {
		return s.Cell("S", "A1", map[string]any{"number": 1, "replaceFormat": false}, CellOptions{ReplaceFormat: true, Style: new("x")})
	}, `{"at":"A1","number":1,"op":"cell","replaceFormat":true,"sheet":"S","style":"x"}`},
	{"Rows", func(s *WriteSession) error { return s.Rows("S", RowsOf[[]any](), RowsOptions{}) }, `{"op":"rows","sheet":"S","rows":[]}`},
	{"Rows", func(s *WriteSession) error {
		return s.Rows("S", RowsOf(WriteRow{Number: new(0), Height: new(0.0), Cells: []any{1}}), RowsOptions{Columns: []Column{{Type: new(""), Style: new("")}, {}}})
	}, `{"columns":[{"style":"","type":""},{}],"op":"rows","sheet":"S","rows":[{"height":0,"row":0,"cells":[1]}]}`},
	{"AppendRows", func(s *WriteSession) error {
		return s.AppendRows("S", RowsOf([]any{1}), RowsOptions{Columns: []Column{}})
	}, `{"columns":[],"op":"appendRows","sheet":"S","rows":[{"cells":[1]}]}`},
	{"ReplaceRows", func(s *WriteSession) error {
		return s.ReplaceRows("S", RowsOf([]any{1}), RowsOptions{Columns: []Column{{}}})
	}, `{"columns":[{}],"op":"replaceRows","sheet":"S","rows":[{"cells":[1]}]}`},
	{"StyleCell", func(s *WriteSession) error { return s.StyleCell("S", "A1", "", StyleCellOptions{}) }, `{"at":"A1","op":"cell","sheet":"S","style":""}`},
	{"StyleCell", func(s *WriteSession) error { return s.StyleCell("S", "A1", "x", StyleCellOptions{ReplaceFormat: true}) }, `{"at":"A1","op":"cell","replaceFormat":true,"sheet":"S","style":"x"}`},
	{"Merge", func(s *WriteSession) error { return s.Merge("S", "A1:B2", MergeOptions{}) }, `{"op":"merge","range":"A1:B2","sheet":"S"}`},
	{"Merge", func(s *WriteSession) error { return s.Merge("S", "A1:B2", MergeOptions{ClearValues: true}) }, `{"clearValues":true,"op":"merge","range":"A1:B2","sheet":"S"}`},
	{"Unmerge", func(s *WriteSession) error { return s.Unmerge("S", "A1:B2") }, `{"op":"unmerge","range":"A1:B2","sheet":"S"}`},
	{"ColumnWidth", func(s *WriteSession) error { return s.ColumnWidth("S", "B:D", 0) }, `{"columns":"B:D","op":"columnWidth","sheet":"S","width":0}`},
	{"ResetColumnWidth", func(s *WriteSession) error { return s.ResetColumnWidth("S", "B") }, `{"columns":"B","op":"columnWidth","sheet":"S","width":null}`},
	{"RowHeight", func(s *WriteSession) error { return s.RowHeight("S", 0, 0) }, `{"height":0,"op":"rowHeight","row":0,"sheet":"S"}`},
	{"ResetRowHeight", func(s *WriteSession) error { return s.ResetRowHeight("S", 4) }, `{"height":null,"op":"rowHeight","row":4,"sheet":"S"}`},
	{"FreezePanes", func(s *WriteSession) error { return s.FreezePanes("S", 0, 2) }, `{"columns":2,"op":"freezePanes","rows":0,"sheet":"S"}`},
	{"ProtectSheet", func(s *WriteSession) error { return s.ProtectSheet("S", ProtectOptions{}) }, `{"op":"protectSheet","sheet":"S"}`},
	{"ProtectSheet", func(s *WriteSession) error {
		return s.ProtectSheet("S", ProtectOptions{Password: new(""), Salt: new(""), SpinCount: new(0), Allow: map[string]bool{}})
	}, `{"allow":{},"op":"protectSheet","password":"","salt":"","sheet":"S","spinCount":0}`},
	{"ProtectSheet", func(s *WriteSession) error {
		return s.ProtectSheet("S", ProtectOptions{Allow: map[string]bool{"sort": true, "selectLockedCells": false}})
	}, `{"allow":{"selectLockedCells":false,"sort":true},"op":"protectSheet","sheet":"S"}`},
	{"UnprotectSheet", func(s *WriteSession) error { return s.UnprotectSheet("S") }, `{"op":"unprotectSheet","sheet":"S"}`},
	{"AutoFilter", func(s *WriteSession) error { return s.AutoFilter("S", "A1:B4") }, `{"op":"autoFilter","range":"A1:B4","sheet":"S"}`},
	{"AutoFilter", func(s *WriteSession) error { return s.AutoFilter("S", "") }, `{"op":"autoFilter","range":"","sheet":"S"}`},
	{"RemoveAutoFilter", func(s *WriteSession) error { return s.RemoveAutoFilter("S") }, `{"op":"autoFilter","range":null,"sheet":"S"}`},
	{"AddTable", func(s *WriteSession) error {
		return s.AddTable("S", "Sales", "A1", []string{"Item", "Amount"}, TableOptions{})
	}, `{"at":"A1","columns":["Item","Amount"],"name":"Sales","op":"addTable","sheet":"S"}`},
	{"AddTable", func(s *WriteSession) error { return s.AddTable("S", "T", "A1", nil, TableOptions{}) }, `{"at":"A1","columns":[],"name":"T","op":"addTable","sheet":"S"}`},
	{"AddTable", func(s *WriteSession) error {
		return s.AddTable("S", "T", "A1", []string{"a"}, TableOptions{LastRow: new(4), TableStyle: new("none"), FilterButtons: new(false)})
	}, `{"at":"A1","columns":["a"],"filterButtons":false,"lastRow":4,"name":"T","op":"addTable","sheet":"S","tableStyle":"none"}`},
	{"AddTable", func(s *WriteSession) error {
		return s.AddTable("S", "T", "A1", []string{}, TableOptions{LastRow: new(0), TableStyle: new(""), FilterButtons: new(true)})
	}, `{"at":"A1","columns":[],"filterButtons":true,"lastRow":0,"name":"T","op":"addTable","sheet":"S","tableStyle":""}`},
	{"AddTable", func(s *WriteSession) error { return s.AddTable("", "", "", nil, TableOptions{}) }, `{"at":"","columns":[],"name":"","op":"addTable","sheet":""}`},
	{"Hyperlink", func(s *WriteSession) error { return s.Hyperlink("", "", HyperlinkOptions{}) }, `{"op":"hyperlink","range":"","sheet":""}`},
	{"Hyperlink", func(s *WriteSession) error {
		return s.Hyperlink("S", "A1", HyperlinkOptions{URL: new(""), DefinedName: new(""), Tooltip: new("")})
	}, `{"definedName":"","op":"hyperlink","range":"A1","sheet":"S","tooltip":"","url":""}`},
	{"Hyperlink", func(s *WriteSession) error {
		return s.Hyperlink("S", "A1", HyperlinkOptions{URL: new("https://example.com/"), Target: &HyperlinkTarget{Sheet: "My Data"}, DefinedName: new("Total"), Tooltip: new("t")})
	}, `{"definedName":"Total","op":"hyperlink","range":"A1","sheet":"S","target":{"sheet":"My Data"},"tooltip":"t","url":"https://example.com/"}`},
	{"Note", func(s *WriteSession) error { return s.Note("S", "B2", "a", NoteOptions{Author: new("")}) }, `{"at":"B2","author":"","op":"note","sheet":"S","text":"a"}`},
	{"Note", func(s *WriteSession) error { return s.Note("", "", "", NoteOptions{}) }, `{"at":"","op":"note","sheet":"","text":""}`},
	{"Hyperlink", func(s *WriteSession) error { return s.Hyperlink("S", "A1", HyperlinkOptions{}) }, `{"op":"hyperlink","range":"A1","sheet":"S"}`},
	{"Hyperlink", func(s *WriteSession) error {
		return s.Hyperlink("S", "A1", HyperlinkOptions{URL: new("https://example.com/"), Tooltip: new("t")})
	}, `{"op":"hyperlink","range":"A1","sheet":"S","tooltip":"t","url":"https://example.com/"}`},
	{"Hyperlink", func(s *WriteSession) error {
		return s.Hyperlink("S", "A2:B2", HyperlinkOptions{Target: &HyperlinkTarget{Sheet: "My Data", Range: new("B2")}})
	}, `{"op":"hyperlink","range":"A2:B2","sheet":"S","target":{"range":"B2","sheet":"My Data"}}`},
	{"Hyperlink", func(s *WriteSession) error {
		return s.Hyperlink("S", "A2", HyperlinkOptions{Target: &HyperlinkTarget{}})
	}, `{"op":"hyperlink","range":"A2","sheet":"S","target":{"sheet":""}}`},
	{"Hyperlink", func(s *WriteSession) error {
		return s.Hyperlink("S", "A3", HyperlinkOptions{DefinedName: new("Total")})
	}, `{"definedName":"Total","op":"hyperlink","range":"A3","sheet":"S"}`},
	{"Note", func(s *WriteSession) error { return s.Note("S", "B2", "a\nb", NoteOptions{Author: new("Kim")}) }, `{"at":"B2","author":"Kim","op":"note","sheet":"S","text":"a\u000ab"}`},
	{"Note", func(s *WriteSession) error { return s.Note("S", "B2", "a", NoteOptions{}) }, `{"at":"B2","op":"note","sheet":"S","text":"a"}`},
}

func TestEachOpMethodSendsWhatItWasGivenAndNoMore(t *testing.T) {
	var calls []func(*WriteSession) error
	var want []string
	for _, tc := range methodLines {
		calls, want = append(calls, tc.call), append(want, tc.line)
	}

	got := sent(t, do(calls...))

	if len(got) != len(want) {
		t.Fatalf("%d lines, want %d", len(got), len(want))
	}
	for i := range want {
		if got[i] != want[i] {
			t.Errorf("got  %s\nwant %s", got[i], want[i])
		}
	}
}

// schemaObject is an object of the Schema.
type schemaObject struct {
	Properties map[string]any `json:"properties"`
	Required   []string       `json:"required"`
}

// opSchema are the ops of the engine's Schema, each with its keys, and those of
// a tagged cell for `cell`, under `cellTags` too. The objects of the row ops are
// under `column` and `row`.
func opSchema(t *testing.T) map[string]schemaObject {
	t.Helper()
	ops, _ := schemaObjects(t)
	return ops
}

// schemaObjects are the ops of [opSchema], and every object of the Schema by
// its name there.
func schemaObjects(t *testing.T) (ops, defs map[string]schemaObject) {
	t.Helper()
	var schema struct {
		AllOf []struct {
			If struct {
				Properties struct{ Op struct{ Const string } }
			}
			Then struct {
				Ref string `json:"$ref"`
			}
		} `json:"allOf"`
		Defs map[string]schemaObject `json:"$defs"`
	}
	if err := json.Unmarshal(readFixture(t, "../../engine/reference/pages/write-ops-schema.json"), &schema); err != nil {
		t.Fatal(err)
	}
	ops = map[string]schemaObject{}
	for _, rule := range schema.AllOf {
		ops[rule.If.Properties.Op.Const] = schema.Defs[strings.TrimPrefix(rule.Then.Ref, "#/$defs/")]
	}
	tags := schema.Defs["cellTags"]
	cell := schemaObject{Properties: maps.Clone(ops["cell"].Properties), Required: ops["cell"].Required}
	maps.Copy(cell.Properties, tags.Properties)
	ops["cell"] = cell
	// A Formula is the tagged cell whose tag is `formula`, so it needs that key.
	ops["cellTags"] = schemaObject{Properties: tags.Properties, Required: []string{"formula"}}
	ops["column"], ops["row"] = schema.Defs["column"], schema.Defs["row"]
	if len(ops) != 30 || len(cell.Properties) != 17 {
		t.Fatalf("%d ops, and `cell` has %d keys", len(ops), len(cell.Properties))
	}
	return ops, schema.Defs
}

// keysOf are the keys of each object in value, by its path: `functions.allow`.
func keysOf(value map[string]any) []string {
	keys := []string{}
	for key, inside := range value {
		keys = append(keys, key)
		if object, is := inside.(map[string]any); is {
			for _, deeper := range keysOf(object) {
				keys = append(keys, key+"."+deeper)
			}
		}
	}
	slices.Sort(keys)
	return keys
}

func TestTheOptionsOfASessionWriteEachKeyOfTheSchema(t *testing.T) {
	_, defs := schemaObjects(t)
	// The keys of an object of the Schema: of the objects written in it, and of
	// those it names that the options have fields for.
	var schemaKeys func(properties map[string]any) []string
	schemaKeys = func(properties map[string]any) []string {
		keys := []string{}
		for key, value := range properties {
			keys = append(keys, key)
			inside := value.(map[string]any)
			ref, _ := inside["$ref"].(string)
			ref = strings.TrimPrefix(ref, "#/$defs/")
			deeper, _ := inside["properties"].(map[string]any)
			if ref == "rules" || ref == "saveProperties" {
				deeper = defs[ref].Properties
			}
			for _, one := range schemaKeys(deeper) {
				keys = append(keys, key+"."+one)
			}
		}
		slices.Sort(keys)
		return keys
	}
	at := time.Date(2024, 1, 31, 0, 0, 0, 0, time.UTC)
	some := []string{"a"}
	rules := VerifyRules{Targets: some, BestEffort: some, AllowFunctions: some, AllowParts: some, FailOn: "warn"}
	create, err := WriteCreateOptions{Default: map[string]any{}, Created: at, Modified: at, Rules: rules}.lines()
	if err != nil {
		t.Fatal(err)
	}
	open, err := WriteOpenOptions{Modified: at, Rules: rules}.lines()
	if err != nil {
		t.Fatal(err)
	}

	for name, line := range map[string][]byte{"createOp": create.first, "openOp": open.first, "saveOp": create.save} {
		var written map[string]any
		if err := json.Unmarshal(line, &written); err != nil {
			t.Fatal(err)
		}
		want := schemaKeys(defs[name].Properties)
		if got := keysOf(written); !slices.Equal(got, want) {
			t.Errorf("%s has the keys %q, and the schema %q", name, got, want)
		}
	}
}

func TestTheSheetStatesAreThoseOfTheSchema(t *testing.T) {
	state := opSchema(t)["setSheetState"].Properties["state"]

	same(t, state, any(map[string]any{"enum": []any{string(Visible), string(Hidden), string(VeryHidden)}}))
}

// withoutMethod are the ops of the Schema that have no method yet: a caller
// sends them with RawOp. An op here that is given a method fails
// TestEachOpAndEachKeyOfTheSchemaHasAnOpMethod until it is taken out.
var withoutMethod = []string{}

func TestEachOpAndEachKeyOfTheSchemaHasAnOpMethod(t *testing.T) {
	want, got := map[string][]string{}, map[string][]string{}
	schema := opSchema(t)
	for _, op := range withoutMethod {
		if _, has := schema[op]; !has {
			t.Errorf("the schema has no op %s", op)
		}
		method := strings.ToUpper(op[:1]) + op[1:]
		if _, has := reflect.TypeFor[*WriteSession]().MethodByName(method); has {
			t.Errorf("%s has a method: take it out of withoutMethod", op)
		}
		delete(schema, op)
	}
	for op, object := range schema {
		switch op {
		case "create", "open", "save", "cellTags":
			// The Writer sends the first three, and the last is no op.
		default:
			want[op] = slices.Sorted(maps.Keys(object.Properties))
		}
	}
	methods := map[string]bool{}
	for _, tc := range methodLines {
		methods[tc.method] = true
		var line map[string]any
		if err := json.Unmarshal([]byte(tc.line), &line); err != nil {
			t.Fatal(err)
		}
		written := map[string][]any{line["op"].(string): {line}}
		if rows, is := line["rows"].([]any); is {
			written["row"] = rows
			written["column"], _ = line["columns"].([]any)
		}
		for name, objects := range written {
			for _, object := range objects {
				for key := range object.(map[string]any) {
					if key != "noSuch" && !slices.Contains(got[name], key) {
						got[name] = append(got[name], key)
					}
				}
			}
			slices.Sort(got[name])
		}
	}

	same(t, got, want)
	of := reflect.TypeFor[*WriteSession]()
	for i := range of.NumMethod() {
		if name := of.Method(i).Name; !methods[name] && name != "RawOp" && name != "Stopped" {
			t.Errorf("no line of %s", name)
		}
	}
}

// falseWhenLeftOut are the bools among the fields that may be left out. The
// engine's reference says of the key of each that it is false then.
var falseWhenLeftOut = []string{"CellOptions.ReplaceFormat", "StyleCellOptions.ReplaceFormat", "MergeOptions.ClearValues"}

func TestAFieldThatMayBeLeftOutCanSayThatItIs(t *testing.T) {
	schema, defs := schemaObjects(t)
	schema["saveProperties"] = defs["saveProperties"]
	data, err := json.Marshal(schema["hyperlink"].Properties["target"])
	if err != nil {
		t.Fatal(err)
	}
	var target schemaObject
	if err := json.Unmarshal(data, &target); err != nil {
		t.Fatal(err)
	}
	schema["target"] = target
	reference := string(readFixture(t, "../../engine/reference/pages/write-ops-content.md"))
	// The structs a caller fills in, and the ops whose keys their fields are.
	structs := map[reflect.Type][]string{
		reflect.TypeFor[WriteCreateOptions](): {"create"},
		reflect.TypeFor[WriteOpenOptions]():   {"open"},
		reflect.TypeFor[Formula]():            {"cellTags"},
		reflect.TypeFor[Column]():             {"column"},
		reflect.TypeFor[WriteRow]():           {"row"},
		reflect.TypeFor[HyperlinkTarget]():    {"target"},
	}
	// The options of the op methods, found by their types, so that none is
	// forgotten here.
	of := reflect.TypeFor[*WriteSession]()
	for i := range of.NumMethod() {
		method := of.Method(i)
		if last := method.Type.In(method.Type.NumIn() - 1); last.Kind() == reflect.Struct && last != of.Elem() {
			op := map[string]string{"StyleCell": "cell"}[method.Name]
			if op == "" {
				op = lowerFirst(method.Name)
			}
			structs[last] = append(structs[last], op)
		}
	}
	same(t, len(structs), 17)

	fields, bools := 0, []string{}
	for options, ops := range structs {
		for i := range options.NumField() {
			field, name := options.Field(i), options.Name()+"."+options.Field(i).Name
			key := map[string]string{"Text": "formula", "Rules": "rules", "Number": "row", "URL": "url"}[field.Name]
			if key == "" {
				key = lowerFirst(field.Name)
			}
			if key == "rules" {
				// As a read takes them: an empty one is none.
				continue
			}
			within := ops
			if key == "created" || key == "modified" {
				// Keys of the op `save`, whichever op starts the session.
				within = []string{"saveProperties"}
			}
			for _, op := range within {
				object, known := schema[op]
				if _, has := object.Properties[key]; !known || !has {
					t.Errorf("%s: the op %s has no key %s", name, op, key)
				}
				if slices.Contains(object.Required, key) {
					if name != "Formula.Text" && name != "WriteRow.Cells" && name != "HyperlinkTarget.Sheet" {
						t.Errorf("%s is not optional", name)
					}
					continue
				}
				fields++
				switch kind := field.Type.Kind(); {
				case kind == reflect.Pointer, kind == reflect.Map, kind == reflect.Slice, kind == reflect.Interface, field.Type == reflect.TypeFor[time.Time]():
				case kind == reflect.Bool:
					if !strings.Contains(between(reference, "\n## "+op+"\n", "\n| `"+key+"` | boolean |", "\n"), "`false` when left out") {
						t.Errorf("%s: the reference does not say that %s is false when it is left out", name, key)
					}
					bools = append(bools, name)
				default:
					t.Errorf("%s is a %s, which cannot say that it is left out", name, field.Type)
				}
			}
		}
	}
	slices.Sort(bools)
	want := slices.Sorted(slices.Values(falseWhenLeftOut))
	same(t, bools, want)
	same(t, fields, 40)
}

// lowerFirst is name with its first letter in lower case.
func lowerFirst(name string) string {
	runes := []rune(name)
	runes[0] = unicode.ToLower(runes[0])
	return string(runes)
}
