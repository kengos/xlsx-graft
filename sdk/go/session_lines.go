package xlsxgraft

import (
	"fmt"
	"time"
	"unicode/utf8"
)

// The lines of a write session that the options of the call make: the
// `create` or `open` op that starts it, and the `save` op that ends it
// (docs/sdk.md § Writing (`write`)).

// sessionLines are the first and the last line of a session, without their
// line feeds.
type sessionLines struct {
	first, save []byte
}

// lines are the lines of a session that creates a workbook. The error says
// which option is wrong.
func (o WriteCreateOptions) lines() (sessionLines, error) {
	return linesOf("create", o.Default, o.Rules, o.Created, o.Modified)
}

// lines are the lines of a session that opens a workbook, as those of
// [WriteCreateOptions].
func (o WriteOpenOptions) lines() (sessionLines, error) {
	return linesOf("open", nil, o.Rules, time.Time{}, o.Modified)
}

// linesOf are the lines of a session whose first op is op. What is not given
// is left out: a nil defaults, no rule, a zero time.
func linesOf(op string, defaults map[string]any, rules VerifyRules, created, modified time.Time) (sessionLines, error) {
	first, save, properties := map[string]any{"op": op}, map[string]any{"op": "save"}, map[string]any{}
	if defaults != nil {
		first["default"] = defaults
	}
	for _, date := range []struct {
		option, key string
		at          time.Time
	}{{"Created", "created", created}, {"Modified", "modified", modified}} {
		if date.at.IsZero() {
			continue
		}
		utc := date.at.UTC()
		if year := utc.Year(); year < 1 || year > 9999 {
			return sessionLines{}, fmt.Errorf("xlsxgraft: %s: the year %d in UTC is not from 1 to 9999", date.option, year)
		}
		properties[date.key] = utc.Format("2006-01-02T15:04:05Z")
		save["properties"] = properties
	}
	if given, err := rules.op(); err != nil {
		return sessionLines{}, err
	} else if len(given) > 0 {
		first["rules"] = given
	}
	var lines [2][]byte
	for i, op := range []map[string]any{first, save} {
		line, fault := optionJSON(op)
		if fault != nil {
			// The dates and the rules were checked, so it is in defaults: the
			// outermost key is `default`, in whose place the message has the
			// option's name.
			fault.path = fault.path[:len(fault.path)-1]
			return sessionLines{}, fmt.Errorf("xlsxgraft: Default: %w", fault)
		}
		lines[i] = line
	}
	return sessionLines{first: lines[0], save: lines[1]}, nil
}

// op are the rules as the first op of a session holds them, those not given
// left out. The error names a rule that is not UTF-8.
func (r VerifyRules) op() (map[string]any, error) {
	rules := map[string]any{}
	for _, rule := range []struct {
		option string
		values []string
		give   func(values []any)
	}{
		{"Targets", r.Targets, func(values []any) { rules["targets"] = values }},
		{"BestEffort", r.BestEffort, func(values []any) { rules["bestEffort"] = values }},
		{"AllowFunctions", r.AllowFunctions, func(values []any) { rules["functions"] = map[string]any{"allow": values} }},
		{"AllowParts", r.AllowParts, func(values []any) { rules["parts"] = map[string]any{"allow": values} }},
	} {
		var values []any
		for i, value := range rule.values {
			if !utf8.ValidString(value) {
				return nil, fmt.Errorf("xlsxgraft: Rules: %s[%d] is not UTF-8", rule.option, i)
			}
			values = append(values, value)
		}
		if values != nil {
			rule.give(values)
		}
	}
	if !utf8.ValidString(r.FailOn) {
		return nil, fmt.Errorf("xlsxgraft: Rules: FailOn is not UTF-8")
	}
	if r.FailOn != "" {
		rules["failOn"] = r.FailOn
	}
	return rules, nil
}
