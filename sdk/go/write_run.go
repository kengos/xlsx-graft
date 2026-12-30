package xlsxgraft

import (
	"context"
	"fmt"
	"os"
)

// run is one write session: the files the CLI reads, the CLI, build, the
// save, and the result, in that order. However build ends, a panic and
// runtime.Goexit included, the CLI is waited for and the files are removed.
func (w *Writer) run(ctx context.Context, books writeBooks, lines sessionLines, build func(*WriteSession) error) (Result[*WriteOutput], error) {
	if d := books.problem(); d != nil {
		return refused[*WriteOutput](*d), nil
	}
	files, d := newWriteFiles(books, w.policy)
	if d != nil {
		return refused[*WriteOutput](*d), nil
	}
	defer files.remove()
	process, err := startWrite(ctx, w.cli, files.args, opsLineLimit(w.policy))
	if err != nil {
		return Result[*WriteOutput]{}, err
	}
	defer func() { _, _ = process.wait() }()
	handle := newWriteHandle(process, lines.first)
	// After an end that saved, the CLI has ended, and this writes to no one.
	defer func() { _ = handle.end(nil) }()

	if err := build(&WriteSession{handle: handle}); err != nil {
		return Result[*WriteOutput]{}, err
	}
	if err := handle.end(lines.save); err != nil {
		return Result[*WriteOutput]{}, err
	}
	ran, err := process.wait()
	if err != nil {
		return Result[*WriteOutput]{}, err
	}
	result := writeResult(ran, handle.callAt)
	if !books.inMemory || !result.Success {
		return result, nil
	}
	return readBack(result, files.output), nil
}

// readBack is result, of a session in memory that saved, with the workbook the
// CLI wrote to path.
func readBack(result Result[*WriteOutput], path string) Result[*WriteOutput] {
	data, err := os.ReadFile(path)
	if err != nil {
		d := problem("io", fmt.Sprintf("the workbook could not be read from the temporary file the CLI wrote it to (%v)", err))
		return Result[*WriteOutput]{Diagnostics: result.Diagnostics, Error: &d}
	}
	result.Value.Workbook = data
	return result
}
