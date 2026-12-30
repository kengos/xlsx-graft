package xlsxgraft

import (
	"strconv"
	"strings"
)

// What `xlsx-graft write` ended with, as a [Result] (docs/sdk.md § Writing
// (`write`)).

// writeExpected is what the CLI's JSON object must hold, for the message of
// `invalid_output`.
const writeExpected = `a boolean "ok" and the sheets, the styles part and the carried diagnostics of the workbook written`

// writeResult reads the result of the finished CLI run ran, which the CLI
// prints with exit status 0, 1 and 2 alike ([reported]). originAt is
// [writeHandle.originAt].
func writeResult(ran run, originAt func(line int) lineOrigin) Result[*WriteOutput] {
	result := reported(ran, 2, writeExpected, writeOutputOf)
	if result.Value != nil {
		result.Value.Stop = stopOf(result.Diagnostics, originAt)
	}
	return result
}

func writeOutputOf(f *fields, o object) *WriteOutput {
	output := &WriteOutput{}
	sheets, _ := objects(f, o, "sheets")
	for _, sheet := range sheets {
		output.Sheets = append(output.Sheets, WriteOutputSheet{
			Name:     get[string](f, sheet, "name"),
			Added:    get[bool](f, sheet, "added"),
			FirstRow: nullable[int](f, sheet, "firstRow"),
			LastRow:  nullable[int](f, sheet, "lastRow"),
			RowsOp:   nullable[string](f, sheet, "rowsOp"),
		})
	}
	if part := nullable[object](f, o, "stylesPart"); part != nil {
		output.StylesPart = &WriteOutputStylesPart{
			CellFormats:      get[int](f, *part, "cellFormats"),
			CellFormatsAdded: get[int](f, *part, "cellFormatsAdded"),
		}
	}
	carried, _ := objects(f, o, "carriedDiagnostics")
	for _, record := range carried {
		output.CarriedDiagnostics = append(output.CarriedDiagnostics, diagnosticOf(f, record))
	}
	return output
}

// stopOf is the call that wrote the line of the first diagnostic that is an
// error, the one the engine stopped at; nil when no call wrote it.
func stopOf(diagnostics []Diagnostic, originAt func(line int) lineOrigin) *WriteOutputStop {
	for _, d := range diagnostics {
		if d.Severity != "error" {
			continue
		}
		// encoding/json reads every number as a float64. A diagnostic of no
		// line gives 0, which is no line.
		line, _ := d.Location["line"].(float64)
		if origin := originAt(int(line)); origin.call != noCall {
			return &WriteOutputStop{Call: origin.call, Item: itemOf(d, origin.item)}
		}
		return nil
	}
	return nil
}

// itemOf is the row d is at, in the rows given to the call that wrote its line,
// which starts with the row first: its pointer is `/rows/N`, or under it. Nil
// for any other pointer, and for a line that no row method wrote.
func itemOf(d Diagnostic, first int) *int {
	pointer, _ := d.Location["pointer"].(string)
	row, isRow := strings.CutPrefix(pointer, "/rows/")
	number, _, _ := strings.Cut(row, "/")
	n, err := strconv.ParseUint(number, 10, 31)
	if first == noItem || !isRow || err != nil {
		return nil
	}
	return new(first + int(n))
}
