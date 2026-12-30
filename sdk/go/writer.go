package xlsxgraft

import (
	"context"
	"os"
)

// Writer creates and edits workbooks under the host's policy, given to
// [NewWriter], by running `xlsx-graft write` (docs/sdk.md § Writing in an
// SDK). Each method starts a session, calls build with it, and saves the
// workbook when build returns nil:
//
//	writer, err := xlsxgraft.NewWriter(nil)
//	if err != nil {
//		return err
//	}
//	result, err := writer.Create(ctx, "report.xlsx", xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
//		return session.RawOp(map[string]any{"op": "addSheet", "name": "Report"})
//	})
//	if err != nil {
//		return err
//	}
//	if !result.Success {
//		// The engine refused something: result.Error or result.Diagnostics.
//	}
//
// # The result
//
// The engine verifies the workbook before it saves it. The result is a
// success when the workbook was saved. What the engine refuses is a failed
// Result and not an error, so check both. Its Value is then a [*WriteOutput]
// with nothing written: a refused op is an `op_invalid` or `op_refused`
// diagnostic, and Value.Stop says which call wrote it; a problem of the
// workbook, a fault of the policy (`policy_invalid`, which also stops the
// session at its first send) and one of the rules (`rules_invalid`) are
// diagnostics too; an input that cannot be read, and an output that cannot be
// written, are an `io` Error. Value is nil when this package got no result: an
// empty path or one that holds a NUL (`invalid_arg`), a temporary file that
// cannot be written or read (`io`), or a CLI that failed (`exit_status`,
// `invalid_output`).
//
// # The error
//
// The error is, with a zero Result, the first of these that there is:
//
//   - the error build returned
//   - the error an op method of the session returned, also when build dropped
//     it: a mistake in the op's arguments, an error of the rows it was given,
//     [ErrRowsUnfinished], or ctx's error
//   - [ErrRowsUnfinished], when build returned nil before a row method did
//   - ctx's error, when ctx was done and the CLI did not end well
//
// Before the session starts, and build is not called then, it is a mistake
// in the options, a [*CLINotFoundError] when the CLI cannot be started, or
// ctx's error. A panic in build, and [runtime.Goexit], go on through the
// method.
//
// # What is saved
//
// The output is replaced whole, or not at all. Nothing is saved unless build
// returns nil. When ctx is done, the CLI is killed. Killed while it saves, it
// may have replaced the output already although the method returns ctx's error,
// so look at the output before you run the session again. A CLI started through
// a script that does not exec it is the script killed: the engine goes on, and
// may replace the output after the method returned, so let the script exec the
// CLI. Killed, the CLI may also leave a file `.xlsx-graft-*` in the output's
// folder, where the engine writes the workbook before it takes its name; this
// package does not remove it, as it may belong to another session.
//
// The policy, and the workbooks of [Writer.CreateBytes] and
// [Writer.OpenBytes], are files in a temporary folder of the call that only
// its user may enter, removed when the call ends, however it ends.
//
// A Writer holds the CLI's path and the policy's JSON, and neither changes, so
// one Writer may be used by any number of goroutines at once.
type Writer struct {
	cli string
	// policy is the policy as JSON, nil when there is none.
	policy []byte
}

// NewWriter makes a Writer for policy, the same as [NewVerifier] takes, with
// the same errors: a nil map is the engine's defaults, and the engine checks
// the policy when a session starts.
func NewWriter(policy map[string]any, opts ...Option) (*Writer, error) {
	cli, err := findCLI(apply(opts).cli, os.Getenv)
	if err != nil {
		return nil, err
	}
	data, err := policyJSON(policy)
	if err != nil {
		return nil, err
	}
	return &Writer{cli: cli, policy: data}, nil
}

// Create writes a new workbook to the path output, from the ops build writes.
// The [Writer] says what it returns.
func (w *Writer) Create(ctx context.Context, output string, options WriteCreateOptions, build func(*WriteSession) error) (Result[*WriteOutput], error) {
	lines, err := options.lines()
	if err != nil {
		return Result[*WriteOutput]{}, err
	}
	return w.run(ctx, writeBooks{output: output}, lines, build)
}

// CreateBytes is as [Writer.Create], the workbook returned in the result's
// Value.Workbook.
func (w *Writer) CreateBytes(ctx context.Context, options WriteCreateOptions, build func(*WriteSession) error) (Result[*WriteOutput], error) {
	lines, err := options.lines()
	if err != nil {
		return Result[*WriteOutput]{}, err
	}
	return w.run(ctx, writeBooks{inMemory: true}, lines, build)
}

// Open edits the workbook at the path input with the ops build writes, and
// writes it to the path output, which may be the same. The engine opens the
// input as the session runs, so build is called for one that cannot be read
// too. The [Writer] says what it returns.
func (w *Writer) Open(ctx context.Context, input, output string, options WriteOpenOptions, build func(*WriteSession) error) (Result[*WriteOutput], error) {
	lines, err := options.lines()
	if err != nil {
		return Result[*WriteOutput]{}, err
	}
	return w.run(ctx, writeBooks{opens: true, input: input, output: output}, lines, build)
}

// OpenBytes is as [Writer.Open], the input being data, and the workbook
// written returned in the result's Value.Workbook. Changing data once build is
// called has no effect.
func (w *Writer) OpenBytes(ctx context.Context, data []byte, options WriteOpenOptions, build func(*WriteSession) error) (Result[*WriteOutput], error) {
	lines, err := options.lines()
	if err != nil {
		return Result[*WriteOutput]{}, err
	}
	return w.run(ctx, writeBooks{inMemory: true, opens: true, data: data}, lines, build)
}
