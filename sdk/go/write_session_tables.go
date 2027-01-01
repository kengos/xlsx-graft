package xlsxgraft

// The op methods for the tables and the filter of a sheet (`xlsx-graft
// reference write-ops-tables`).

// AddTable adds the table name with its header cell at at (`A1`) and the names
// columns from the left, which the op writes to the header row. On a sheet the
// session added, call it before the rows of the table. Without options.LastRow
// the table ends at the last row the sheet has when the workbook is saved,
// whatever its columns, and at least at the row below the header; a LastRow
// that is given is at least the row below the header row. A nil columns is sent
// as an empty one, which the engine refuses in the [Result], as it does a name
// that is taken.
func (s *WriteSession) AddTable(sheet, name, at string, columns []string, options TableOptions) error {
	names := make([]any, len(columns))
	for i, column := range columns {
		names[i] = column
	}
	return s.write(callOf("AddTable", sheet, name, at), opLine{"op": "addTable", "sheet": sheet, "name": name, "at": at, "columns": names}.
		optional("lastRow", options.LastRow).
		optional("tableStyle", options.TableStyle).
		optional("filterButtons", options.FilterButtons))
}

// AutoFilter gives sheet the filter buttons of a range, such as `A1:D10`, in
// place of the filter it has. [WriteSession.RemoveAutoFilter] removes the
// filter; an empty range is sent, and the engine refuses it in the [Result].
func (s *WriteSession) AutoFilter(sheet, cells string) error {
	return s.write(callOf("AutoFilter", sheet, cells), opLine{"op": "autoFilter", "sheet": sheet, "range": cells})
}

// RemoveAutoFilter removes the filter of sheet and the defined name Excel keeps
// for it, and does nothing on a sheet that has neither.
func (s *WriteSession) RemoveAutoFilter(sheet string) error {
	return s.write(callOf("RemoveAutoFilter", sheet), opLine{"op": "autoFilter", "sheet": sheet, "range": nil})
}
