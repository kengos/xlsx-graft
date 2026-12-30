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
