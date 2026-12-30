// Package xlsxgraft is the Go binding for xlsx-graft, an engine that reads,
// verifies, creates and edits xlsx workbooks.
//
// The engine is its CLI, xlsx-graft, run as a subprocess; nothing here
// reimplements it. A call returns a [Result] rather than failing with an
// error: whether the call worked, the value when it did, and the diagnostics
// either way. The error beside it is a setup with no runnable CLI in it
// ([*CLINotFoundError]), a sheet request the CLI refuses
// ([*InvalidRequestError], from [Viewer.DescribeSheet] and
// [Viewer.DescribeSheetBytes]), a context that is done, a policy or an option
// that cannot be written, and for the calls that take a function of the
// caller's ([Open] and the methods of [Writer]) the caller's own: the error the
// function returned, and a mistake in what it gave this package, such as a
// negative sheet index or an argument that an op
// method of [WriteSession] does not take.
//
//	result, err := xlsxgraft.Open(ctx, "book.xlsx", func(book *xlsxgraft.Book) (int, error) {
//		rows := book.SheetAt(0).Rows()
//		defer rows.Close()
//		count := 0
//		for rows.Next() {
//			count++
//		}
//		return count, rows.Err()
//	})
//	if err != nil {
//		log.Fatal(err)
//	}
//	if result.Success {
//		fmt.Println(result.Value, "rows")
//	}
//
// A [Verifier] checks a workbook against the host's policy and the rules of
// the call, by running `xlsx-graft verify`:
//
//	verifier, err := xlsxgraft.NewVerifier(map[string]any{"maxEntries": 1000})
//	if err != nil {
//		log.Fatal(err)
//	}
//	result, err := verifier.Verify(ctx, "book.xlsx", xlsxgraft.VerifyRules{AllowParts: []string{"macro"}})
//	if err != nil {
//		log.Fatal(err)
//	}
//	fmt.Println(result.Success)
//
// A [Viewer] shows the parts of a workbook ([Viewer.Tree]) and the cells of
// one sheet ([Viewer.DescribeSheet]), by running `xlsx-graft tree` and
// `xlsx-graft describe-sheet`:
//
//	viewer, err := xlsxgraft.NewViewer()
//	if err != nil {
//		log.Fatal(err)
//	}
//	grid, err := viewer.DescribeSheet(ctx, "book.xlsx", xlsxgraft.SheetRequest{MaxRows: 20})
//	if err != nil {
//		log.Fatal(err)
//	}
//	if grid.Value != nil {
//		fmt.Println(len(grid.Value.Rows), "rows")
//	}
//
// A [Writer] creates a workbook or edits one, by running `xlsx-graft write`. A
// function of the caller's writes the sheets, the styles and the rows with the
// methods of a [WriteSession], and the workbook is saved when it returns nil:
//
//	writer, err := xlsxgraft.NewWriter(nil)
//	if err != nil {
//		log.Fatal(err)
//	}
//	written, err := writer.Create(ctx, "new.xlsx", xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
//		if err := session.AddSheet("Data", xlsxgraft.AddSheetOptions{}); err != nil {
//			return err
//		}
//		return session.Rows("Data", xlsxgraft.RowsOf([]any{"Item", "Total"}, []any{"a", 12.5}), xlsxgraft.RowsOptions{})
//	})
//	if err != nil {
//		log.Fatal(err)
//	}
//	if !written.Success {
//		log.Fatal(written.Error, written.Diagnostics)
//	}
//
// A nil error does not say that the workbook was saved: what the engine refuses
// is in the [Result]. [WriteSession.Rows] says how to write rows that are read
// from a database, a channel or another workbook, [WriteSession.Cell] the values
// a cell takes, and the README of this module has an example of each way to
// write.
package xlsxgraft
