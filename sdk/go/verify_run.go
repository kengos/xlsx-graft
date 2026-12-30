package xlsxgraft

import (
	"context"
	"os"
	"slices"
	"strings"
)

// One run of `xlsx-graft verify` for a [Verifier] (docs/sdk.md § Verifying
// (`verify`)): checking the path and the arguments, writing the temporary files,
// building the CLI's arguments, and reading the result the CLI printed.

// verifyPath verifies the workbook at path.
func (v *Verifier) verifyPath(ctx context.Context, path string, rules VerifyRules) (Result[struct{}], error) {
	if d := pathProblem(path); d != nil {
		return refused[struct{}](*d), nil
	}
	if rules.hasNUL() {
		return refused[struct{}](problem("invalid_arg", "an argument must not hold a NUL")), nil
	}
	return v.run(ctx, path, rules)
}

// verifyData verifies the workbook data holds, written to a temporary file
// first, which is removed when the run ends.
func (v *Verifier) verifyData(ctx context.Context, data []byte, rules VerifyRules) (Result[struct{}], error) {
	if rules.hasNUL() {
		return refused[struct{}](problem("invalid_arg", "an argument must not hold a NUL")), nil
	}
	path, err := writeTemporary(os.TempDir(), "xlsx-graft-*.xlsx", data)
	if err != nil {
		return refused[struct{}](notWritten("the workbook", err)), nil
	}
	defer func() { _ = os.Remove(path) }()
	return v.run(ctx, path, rules)
}

// run runs the CLI on the workbook at path, with the policy written to a
// temporary file of its own, which is removed when the run ends.
func (v *Verifier) run(ctx context.Context, path string, rules VerifyRules) (Result[struct{}], error) {
	args := []string{"verify", "--format", "json"}
	if v.policy != nil {
		file, err := writeTemporary(os.TempDir(), "xlsx-graft-*.json", v.policy)
		if err != nil {
			return refused[struct{}](notWritten("the policy", err)), nil
		}
		defer func() { _ = os.Remove(file) }()
		args = append(args, "--policy="+file)
	}
	args = append(args, rules.args()...)
	ran, err := runCLI(ctx, v.cli, append(args, "--", path)...)
	if err != nil {
		return Result[struct{}]{}, err
	}
	return verified(ran), nil
}

// args are the rules as arguments of the CLI, each value in one argument
// with its flag (`--target=excel >= 2016`), so that a value starting with `-`
// is not read as a flag.
func (r VerifyRules) args() []string {
	var args []string
	for _, rule := range []struct {
		flag   string
		values []string
	}{
		{"--target=", r.Targets},
		{"--best-effort=", r.BestEffort},
		{"--allow-function=", r.AllowFunctions},
		{"--allow-part=", r.AllowParts},
	} {
		for _, value := range rule.values {
			args = append(args, rule.flag+value)
		}
	}
	if r.FailOn != "" {
		args = append(args, "--fail-on="+r.FailOn)
	}
	return args
}

// hasNUL reports whether a value of the rules holds a NUL, which cannot be
// part of an argument of a process.
func (r VerifyRules) hasNUL() bool {
	for _, values := range [][]string{r.Targets, r.BestEffort, r.AllowFunctions, r.AllowParts, {r.FailOn}} {
		if slices.ContainsFunc(values, func(value string) bool { return strings.ContainsRune(value, 0) }) {
			return true
		}
	}
	return false
}

// verified reads the result of the finished CLI run ran, which has no value
// of its own. The CLI prints the result with exit status 0, 1 and 2 alike
// ([reported]).
func verified(ran run) Result[struct{}] {
	return reported(ran, 2, `a boolean "ok"`, func(*fields, object) struct{} { return struct{}{} })
}
