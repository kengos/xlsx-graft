package xlsxgraft

import (
	"encoding/json"
	"fmt"
)

// The host's policy, as a constructor takes it.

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
