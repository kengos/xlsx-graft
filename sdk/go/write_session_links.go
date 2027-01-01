package xlsxgraft

// The op methods for the links and the notes of a sheet (`xlsx-graft reference
// write-ops-links`).

// Hyperlink adds a link to a cell or a range of sheet, such as `A1`, to one of
// options.URL, options.Target and options.DefinedName, or replaces the link of
// the same range. A link that shares a cell with another and has not the same
// range is refused when the workbook is saved (`hyperlink_overlap`). The op
// writes no text and no format. The engine refuses, in the [Result], options
// with none of the three or with more than one.
func (s *WriteSession) Hyperlink(sheet, cells string, options HyperlinkOptions) error {
	return s.write(callOf("Hyperlink", sheet, cells), opLine{"op": "hyperlink", "sheet": sheet, "range": cells}.
		optional("url", options.URL).
		optional("target", options.Target).
		optional("definedName", options.DefinedName).
		optional("tooltip", options.Tooltip))
}

// Note gives the cell at of sheet (`B2`) the note text, by options.Author if
// given. It replaces the note of the cell.
func (s *WriteSession) Note(sheet, at, text string, options NoteOptions) error {
	return s.write(callOf("Note", sheet, at), opLine{"op": "note", "sheet": sheet, "at": at, "text": text}.
		optional("author", options.Author))
}
