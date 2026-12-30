package xlsxgraft

import "fmt"

// Writes a row, and the head of the ops that rows go in, as JSON.

// rowsHead is the op name on sheet up to its rows, without them: the engine
// reads an op in its order, so what the rows are read by comes before them.
func rowsHead(name, sheet string, options RowsOptions) ([]byte, *jsonFault) {
	head, fault := optionJSON(opLine{"op": name, "sheet": sheet}.optional("columns", options.Columns))
	if fault != nil {
		return nil, fault
	}
	return append(head[:len(head)-1], `,"rows":[`...), nil
}

// columnsJSON are columns as the values that JSON is written of.
func columnsJSON(columns []Column) []any {
	values := make([]any, len(columns))
	for i, column := range columns {
		values[i] = map[string]any(opLine{}.optional("type", column.Type).optional("style", column.Style))
	}
	return values
}

// appendRow appends row, its cells last.
func appendRow(out []byte, row WriteRow) ([]byte, *jsonFault) {
	start := len(out)
	out, fault := jsonEncoder{}.object(out, opLine{}.optional("row", row.Number).optional("height", row.Height), 1)
	if fault != nil {
		return nil, fault
	}
	if out = out[:len(out)-1]; len(out) > start+1 {
		out = append(out, ',')
	}
	out = append(out, `"cells":[`...)
	for i, value := range row.Cells {
		if i > 0 {
			out = append(out, ',')
		}
		if out, fault = appendCell(out, value); fault != nil {
			fault.path = append(fault.path, fmt.Sprintf("[%d]", i), ".cells")
			return nil, fault
		}
	}
	return append(out, "]}"...), nil
}

// appendCell appends a cell of a row: a plain value as it is, which its column's
// type is for, and any other as a tagged cell.
func appendCell(out []byte, value any) ([]byte, *jsonFault) {
	if isPlain(value) {
		return jsonEncoder{}.value(out, value, 1)
	}
	members, fault := cellMembers(value)
	if fault != nil {
		return nil, fault
	}
	return jsonEncoder{}.object(out, members, 1)
}
