package xlsxgraft

import (
	"os"
	"path/filepath"
)

// writeBooks are the workbooks of a session: the one it opens, and where it
// writes.
type writeBooks struct {
	// inMemory is whether both are bytes rather than paths.
	inMemory bool
	// opens is whether the session opens a workbook rather than creates one.
	opens         bool
	input, output string
	data          []byte
}

// problem is why a path cannot be an argument of the CLI, or nil.
func (b writeBooks) problem() *Diagnostic {
	if b.inMemory {
		return nil
	}
	if b.opens {
		if d := pathProblem(b.input); d != nil {
			return d
		}
	}
	return pathProblem(b.output)
}

// writeFiles are the arguments of one run of `xlsx-graft write`, and the
// files of it that are this package's own: the policy, and the workbooks of a
// session in memory. They are in one folder that only this user may enter
// (os.MkdirTemp makes it 0700).
type writeFiles struct {
	args []string
	// folder is "" when no file is needed.
	folder string
	output string
}

// newWriteFiles writes the files the CLI reads. When one cannot be written,
// nothing is left, and the diagnostic says why.
func newWriteFiles(books writeBooks, policy []byte) (*writeFiles, *Diagnostic) {
	f := &writeFiles{output: books.output}
	type file struct {
		// what is what the file holds, for a message.
		what, name string
		data       []byte
	}
	var files []file
	// what is what is written now, at first what the folder is for.
	what := "the policy"
	if policy != nil {
		files = append(files, file{what, "policy.json", policy})
	}
	if books.inMemory {
		what = "the workbook"
		if books.opens {
			files = append(files, file{what, "input.xlsx", books.data})
		}
	}
	if books.inMemory || policy != nil {
		folder, err := os.MkdirTemp(os.TempDir(), "xlsx-graft-*")
		for _, file := range files {
			if err == nil {
				what = file.what
				err = os.WriteFile(filepath.Join(folder, file.name), file.data, 0o600)
			}
		}
		if err != nil {
			// folder is "" when none was made, and removing it does nothing.
			_ = os.RemoveAll(folder)
			d := notWritten(what, err)
			return nil, &d
		}
		f.folder = folder
	}
	if books.inMemory {
		books.input, f.output = filepath.Join(f.folder, "input.xlsx"), filepath.Join(f.folder, "output.xlsx")
	}

	// Each option is one argument, so that a value starting with `-` is not
	// read as a flag.
	f.args = []string{"write", "--format", "json"}
	if policy != nil {
		f.args = append(f.args, "--policy="+filepath.Join(f.folder, "policy.json"))
	}
	f.args = append(f.args, "--output="+f.output)
	if books.opens {
		f.args = append(f.args, "--", books.input)
	}
	return f, nil
}

// remove removes the folder and all in it, also a file the CLI left when it
// was killed.
func (f *writeFiles) remove() {
	// "" is no folder, and removing it does nothing.
	_ = os.RemoveAll(f.folder)
}
