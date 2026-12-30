package xlsxgraft

// The op methods that change the workbook as a whole: its sheets, its defined
// names and the styles a session declares (`xlsx-graft reference
// write-ops-workbook`).

// AddSheet adds the sheet name, after the last sheet or at options.Position.
// In a workbook the session creates, every op but [WriteSession.Style] is
// refused before the first AddSheet, whose position can only be 1. The engine
// refuses a position past the end. An empty name is sent, and the engine
// refuses it.
//
// The error is as [WriteSession] says for every op method: a mistake in the
// arguments that cannot be written, such as text that is not UTF-8. What the
// engine refuses, here a name that is taken, is in the [Result] and not in the
// error.
func (s *WriteSession) AddSheet(name string, options AddSheetOptions) error {
	return s.write(callOf("AddSheet", name), opLine{"op": "addSheet", "name": name}.optional("position", options.Position))
}

// RenameSheet gives sheet the name name. The engine refuses an empty one, in
// the [Result].
func (s *WriteSession) RenameSheet(sheet, name string) error {
	return s.write(callOf("RenameSheet", sheet), opLine{"op": "renameSheet", "sheet": sheet, "name": name})
}

// DeleteSheet deletes sheet. The engine refuses the only sheet, and the only
// one that is visible, in the [Result].
func (s *WriteSession) DeleteSheet(sheet string) error {
	return s.write(callOf("DeleteSheet", sheet), opLine{"op": "deleteSheet", "sheet": sheet})
}

// MoveSheet moves sheet to position, counted from 1. A 0 is sent, and the
// engine refuses it in the [Result]. The engine refuses a position past the
// last sheet too.
func (s *WriteSession) MoveSheet(sheet string, position int) error {
	return s.write(callOf("MoveSheet", sheet), opLine{"op": "moveSheet", "sheet": sheet, "position": position})
}

// SetSheetState makes sheet [Visible], [Hidden] or [VeryHidden]. Another
// state, the empty one too, is sent, and the engine refuses it in the
// [Result]. The engine refuses to hide the only visible sheet.
func (s *WriteSession) SetSheetState(sheet string, state SheetState) error {
	return s.write(callOf("SetSheetState", sheet), opLine{"op": "setSheetState", "sheet": sheet, "state": string(state)})
}

// ActivateSheet makes sheet the one the workbook opens at. The engine refuses
// a sheet that is hidden, in the [Result].
func (s *WriteSession) ActivateSheet(sheet string) error {
	return s.write(callOf("ActivateSheet", sheet), opLine{"op": "activateSheet", "sheet": sheet})
}

// SetDefinedName sets the defined name name to formula, which has no leading
// `=`, for the workbook or for the sheet options.Scope. It replaces the one of
// that name and scope. The engine does not refuse a leading `=`, unlike that
// of a [Formula], and saves it as part of the name's formula: leave it out. An
// empty name or formula is sent, and the engine refuses
// it in the [Result].
func (s *WriteSession) SetDefinedName(name, formula string, options DefinedNameOptions) error {
	return s.write(callOf("SetDefinedName", name), opLine{"op": "setDefinedName", "name": name, "formula": formula}.optional("scope", options.Scope))
}

// RemoveDefinedName removes the defined name name of the workbook, or of the
// sheet options.Scope. The engine refuses a name there is none of, in the
// [Result].
func (s *WriteSession) RemoveDefinedName(name string, options DefinedNameOptions) error {
	return s.write(callOf("RemoveDefinedName", name), opLine{"op": "removeDefinedName", "name": name}.optional("scope", options.Scope))
}

// Style declares format under name, for the cells written after it to name
// ([Cell], [CellOptions], [WriteSession.StyleCell]). It changes nothing in the
// workbook until a cell uses it. The engine refuses a name declared before, in
// the [Result]. An empty one is sent, and the engine refuses it there too.
//
//	session.Style("money", xlsxgraft.StyleFormat{NumberFormat: new("#,##0.00")})
func (s *WriteSession) Style(name string, format StyleFormat) error {
	return s.write(callOf("Style", name), opLine{"op": "style", "name": name}.
		optional("font", format.Font).
		optional("fill", format.Fill).
		optional("border", format.Border).
		optional("numberFormat", format.NumberFormat).
		optional("alignment", format.Alignment).
		optional("protection", format.Protection))
}
