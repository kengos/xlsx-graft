package xlsxgraft

import (
	"encoding/json"
	"fmt"
)

// The host's policy: as the CLI reads it, and the one limit of it that this
// package keeps to itself, the length of a line it sends.

// policyJSON is policy as the JSON the CLI's `--policy` reads, nil for a nil
// map, which is no policy. The error wraps json.Marshal's when the policy
// cannot be written as JSON.
func policyJSON(policy map[string]any) ([]byte, error) {
	if policy == nil {
		return nil, nil
	}
	data, err := json.Marshal(policy)
	if err != nil {
		return nil, fmt.Errorf("xlsxgraft: the policy cannot be written as JSON: %w", err)
	}
	return data, nil
}

// mostOpsLine is the longest line this package makes when it decides itself
// where a line of a write session ends, in bytes without its line feed.
const mostOpsLine = 64 * 1024

// opsLineLimit is mostOpsLine, or the `maxOpsLineBytes` of policy, as
// [policyJSON] writes it, when that is less. A value that is no whole number
// from 1 is not looked at: the engine refuses such a policy, and reads no op.
func opsLineLimit(policy []byte) int {
	limit := 0
	if o, err := objectOf(policy); err == nil {
		limit = get[int](&fields{}, o, "maxOpsLineBytes")
	}
	if limit < 1 {
		return mostOpsLine
	}
	return min(limit, mostOpsLine)
}
