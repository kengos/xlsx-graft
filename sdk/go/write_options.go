package xlsxgraft

import "time"

// WriteCreateOptions are the options of [Writer.Create] and
// [Writer.CreateBytes], each optional.
type WriteCreateOptions struct {
	// Default is the `default` of the `create` op, by the engine's names: the
	// font and the row height of the new workbook (`{"font": {"name": "Arial",
	// "size": 10}, "rowHeight": 15}`). Its values are nil, a string, a bool,
	// an integer, a finite float, a map[string]any and a []any. Nil leaves
	// the engine's own; an empty map is sent, and means the same.
	Default map[string]any
	// Created and Modified are the dates of the workbook's properties
	// (`docProps/core.xml`), written in UTC, the part of a second cut off. A
	// zero time ([time.Time.IsZero]) is not sent: with one of the two, both
	// dates are that one, and with neither the workbook has no dates. So the
	// zero time a failed [time.Parse] returns is a workbook without that date,
	// and a success. The year in UTC must be from 1 to 9999.
	Created, Modified time.Time
	// Rules are the rules of the session, as a [Verifier] takes them.
	Rules VerifyRules
}

// WriteOpenOptions are the options of [Writer.Open] and [Writer.OpenBytes],
// each optional.
type WriteOpenOptions struct {
	// Modified is the modified date of the workbook's properties, as that of
	// [WriteCreateOptions]. A zero time is not sent, and the workbook keeps
	// the date it has.
	Modified time.Time
	// Rules are the rules of the session, as a [Verifier] takes them.
	Rules VerifyRules
}

// AddSheetOptions are the options of [WriteSession.AddSheet].
type AddSheetOptions struct {
	// Position is where the sheet goes, counted from 1. Nil puts it last.
	Position *int
}

// DefinedNameOptions are the options of [WriteSession.SetDefinedName] and
// [WriteSession.RemoveDefinedName].
type DefinedNameOptions struct {
	// Scope is the sheet the name is scoped to. Nil is the whole workbook.
	Scope *string
}

// StyleFormat is the format [WriteSession.Style] declares. What it leaves out
// of a cell's format stays as it is. The maps are by the engine's names
// (`xlsx-graft reference write-ops-workbook`), and their values are nil, a
// string, a bool, an integer, a finite float, a map[string]any and a []any. An
// empty map is sent.
type StyleFormat struct {
	// Font is such as `{"name": "Arial", "size": 11, "bold": true, "color":
	// "#FF0000"}`. Nil leaves the font as it is.
	Font map[string]any
	// Fill is such as `{"pattern": "solid", "foreground": "#DDEBF7"}`. Nil
	// leaves the fill as it is; an empty map is refused by the engine, which
	// asks for `pattern`.
	Fill map[string]any
	// Border is such as `{"bottom": {"style": "thin"}}`. Nil leaves the border
	// as it is.
	Border map[string]any
	// NumberFormat is a number format code, such as `#,##0.00`. Nil leaves it
	// as it is.
	NumberFormat *string
	// Alignment is such as `{"horizontal": "center", "wrapText": true}`. Nil
	// leaves the alignment as it is.
	Alignment map[string]any
	// Protection is such as `{"locked": false}`. Nil leaves it as it is.
	Protection map[string]any
}

// RowsOptions are the options of [WriteSession.Rows],
// [WriteSession.AppendRows] and [WriteSession.ReplaceRows].
type RowsOptions struct {
	// Columns declares the columns of the rows, the first being column A. It
	// may be shorter than a row. Nil declares none.
	Columns []Column
}

// Column is how a row method writes the cells of one column.
type Column struct {
	// Type is the kind of the strings, the numbers and the bools in the
	// column: `auto`, `string`, `number`, `bool`, `date`, `time`, `datetime`
	// or `duration` (`xlsx-graft reference rows-json`). Nil is `auto`, each
	// value being what it is. The engine turns none into another kind, and
	// refuses one the type does not take, in the [Result]: a `number` column
	// takes no string, not "12.5" either, so parse it first, and no heading,
	// so give a heading as a [Text], or in a call before without Columns. The
	// last four take a string ("2024-01-31" with `date`), and write a number:
	// give the column a Style whose NumberFormat is one of a date or a time,
	// or it is shown, and read back, as a number. A [Text], a [Date] and the
	// other types of this package and of package time are what they are
	// whatever the type is.
	Type *string
	// Style is the name of a style that [WriteSession.Style] declared, for the
	// cells of the column that have none of their own. Nil gives them no
	// format.
	Style *string
}

// CellOptions are the options of [WriteSession.Cell].
type CellOptions struct {
	// Style is the name of a style that [WriteSession.Style] declared, laid
	// over the format the cell has. Nil keeps that format. It is an error with
	// a value that has a style of its own: a [Cell], a [Formula] whose Style is
	// not nil, or a map with the key `style`.
	Style *string
	// ReplaceFormat gives the cell the format of the style alone, in place of
	// its own. It needs a style, and a sheet the workbook had.
	ReplaceFormat bool
}

// StyleCellOptions are the options of [WriteSession.StyleCell].
type StyleCellOptions struct {
	// ReplaceFormat gives the cell the format of the style alone, in place of
	// its own, on a sheet the workbook had.
	ReplaceFormat bool
}

// MergeOptions are the options of [WriteSession.Merge].
type MergeOptions struct {
	// ClearValues clears the values of the cells but the top-left one, on a
	// sheet the workbook had. False keeps those values in the workbook, where
	// Excel does not show them.
	ClearValues bool
}

// ProtectOptions are the options of [WriteSession.ProtectSheet].
type ProtectOptions struct {
	// Password is asked for to remove the protection. Nil protects the sheet
	// without one; an empty one is refused by the engine. The engine takes 1 to
	// 255 UTF-16 code units.
	Password *string
	// Salt is the salt of the password's hash, 16 bytes in base64. Nil is
	// random. The engine takes it only with a Password.
	Salt *string
	// SpinCount is the spin count of the password's hash. Nil is 100000. The
	// engine takes 1 to 10000000, and only with a Password.
	SpinCount *int
	// Allow is what the protected sheet allows, by the engine's names
	// (`xlsx-graft reference write-ops-content`): `{"sort": true}`. Nil, and
	// what the map leaves out, is as Excel protects a sheet: selecting cells
	// alone is allowed.
	Allow map[string]bool
}

// TableOptions are the options of [WriteSession.AddTable].
type TableOptions struct {
	// LastRow is the last row of the table, at least the row below the header
	// row. Nil ends the table at the last row the sheet has when the workbook
	// is saved, whatever its columns, and at least at the row below the header.
	LastRow *int
	// TableStyle is a table style built into Excel, such as
	// `TableStyleLight1`; `none` is no style. Nil is `TableStyleMedium2`.
	TableStyle *string
	// FilterButtons false leaves the filter buttons off the header cells. Nil
	// is true.
	FilterButtons *bool
}

// HyperlinkOptions are where a link of [WriteSession.Hyperlink] goes, one of
// URL, Target and DefinedName, and what is shown over it.
type HyperlinkOptions struct {
	// URL is the address of a page or a mail address: `http://`, `https://` or
	// `mailto:` and something after it.
	URL *string
	// Target are cells of the workbook.
	Target *HyperlinkTarget
	// DefinedName is a defined name of the workbook or of the sheet of the
	// link.
	DefinedName *string
	// Tooltip is shown when the pointer is over the link. Nil shows a text of
	// Excel's own.
	Tooltip *string
}

// HyperlinkTarget are the cells of the workbook a link goes to.
type HyperlinkTarget struct {
	// Sheet is the name of a worksheet, letter case aside.
	Sheet string
	// Range is a cell or a range of the sheet. Nil is `A1`.
	Range *string
}

// NoteOptions are the options of [WriteSession.Note].
type NoteOptions struct {
	// Author is who wrote the note. Nil leaves it empty.
	Author *string
}
