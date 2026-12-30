//go:build unix

package xlsxgraft

import (
	"context"
	"errors"
	"os"
	"syscall"
	"testing"
)

// The CLI when the system gives no more files, so that the pipes to it cannot
// be made.

// withFiles calls f while this process can open free more files and no more.
func withFiles(t *testing.T, free int, f func()) {
	t.Helper()
	var limit syscall.Rlimit
	if err := syscall.Getrlimit(syscall.RLIMIT_NOFILE, &limit); err != nil {
		t.Fatal(err)
	}
	lowered := limit
	lowered.Cur = 100
	if err := syscall.Setrlimit(syscall.RLIMIT_NOFILE, &lowered); err != nil {
		t.Fatal(err)
	}
	var held []*os.File
	defer func() {
		for _, file := range held {
			_ = file.Close()
		}
		if err := syscall.Setrlimit(syscall.RLIMIT_NOFILE, &limit); err != nil {
			t.Fatal(err)
		}
	}()
	for {
		file, err := os.Open(os.DevNull)
		if err != nil {
			break
		}
		held = append(held, file)
	}
	if len(held) < free {
		t.Fatalf("%d files of 100 are free", len(held))
	}
	for _, file := range held[len(held)-free:] {
		_ = file.Close()
	}
	held = held[:len(held)-free]
	f()
}

// noPipe checks that start, which starts the CLI under ctx, says that it
// cannot be started, or that ctx is done.
func noPipe(t *testing.T, start func(ctx context.Context) error) {
	t.Helper()
	done, cancel := context.WithCancel(context.Background())
	cancel()
	// A pipe takes two files, so none can be made with 0 or 1, and the second
	// of a run not with 2 or 3.
	for free := range 4 {
		var failed, canceled error
		withFiles(t, free, func() {
			failed = start(context.Background())
			canceled = start(done)
		})

		var notFound *CLINotFoundError
		if !errors.As(failed, &notFound) || !errors.Is(failed, syscall.EMFILE) {
			t.Errorf("%d files free: error = %v (%T)", free, failed, failed)
		}
		if canceled != context.Canceled {
			t.Errorf("%d files free, ctx done: error = %v", free, canceled)
		}
	}
}

func TestAWriterWithoutAPipeSaysThatTheCLICannotBeStarted(t *testing.T) {
	writer := engineWriter(t, nil)
	noPipe(t, func(ctx context.Context) error {
		result, err := writer.Create(ctx, "out.xlsx", WriteCreateOptions{}, notCalled(t))
		same(t, result, Result[*WriteOutput]{})
		return err
	})
}

func TestReadingRowsWithoutAPipeSaysThatTheCLICannotBeStarted(t *testing.T) {
	cli, path := engineCLI(t), writeWorkbook(t, worksheet("A", ""))
	noPipe(t, func(ctx context.Context) error {
		_, err := Open(ctx, path, func(book *Book) (int, error) {
			rows := book.SheetAt(0).Rows()
			if rows.Next() {
				t.Error("a row")
			}
			return 0, rows.Err()
		}, WithCLI(cli))
		return err
	})
}
