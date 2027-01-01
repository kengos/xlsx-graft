package xlsxgraft_test

import (
	"context"
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net/http"
	"strings"
	"time"

	xlsxgraft "github.com/kengos/xlsx-graft/sdk/go"
)

// The Go examples of the README's section "Writing a workbook", which
// readme_test.go runs. Below the next line, this file is the section's code
// blocks, in their order; TestTheReadmeHoldsTheExamplesThatRun fails when the two
// differ.

// --- the README's code blocks ---

// createReport writes a workbook of one sheet to the file output.
func createReport(ctx context.Context, output string) error {
	writer, err := xlsxgraft.NewWriter(nil)
	if err != nil {
		return err
	}
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.Style("Head", xlsxgraft.StyleFormat{Font: map[string]any{"bold": true}}); err != nil {
			return err
		}
		if err := session.Style("Day", xlsxgraft.StyleFormat{NumberFormat: new("yyyy-mm-dd")}); err != nil {
			return err
		}
		if err := session.AddSheet("Report", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		if err := session.FreezePanes("Report", 1, 0); err != nil {
			return err
		}
		return session.Rows("Report", xlsxgraft.RowsOf(
			[]any{xlsxgraft.Cell{Value: "Item", Style: "Head"}, xlsxgraft.Cell{Value: "Day", Style: "Head"}, xlsxgraft.Cell{Value: "Total", Style: "Head"}},
			[]any{"a", xlsxgraft.Date{Year: 2026, Month: time.January, Day: 15}, 1200},
			[]any{"b", xlsxgraft.Date{Year: 2026, Month: time.January, Day: 16}, 980.5},
			[]any{"Sum", nil, xlsxgraft.Formula{Text: "SUM(C2:C3)", Result: 2180.5}},
		), xlsxgraft.RowsOptions{Columns: []xlsxgraft.Column{{}, {Style: new("Day")}}})
	})
	if err != nil {
		return err
	}
	return failure(result)
}

// failure is nil when the call worked, and else says why it did not.
func failure[T any](result xlsxgraft.Result[T]) error {
	if result.Success {
		return nil
	}
	reasons := []string{"xlsx-graft failed"}
	if result.Error != nil {
		reasons = append(reasons, result.Error.Code+": "+result.Error.Message)
	}
	for _, d := range result.Diagnostics {
		reasons = append(reasons, d.Code+": "+d.Message)
	}
	return errors.New(strings.Join(reasons, "\n"))
}

// exportOrders writes the orders of db to the file output.
func exportOrders(ctx context.Context, writer *xlsxgraft.Writer, db *sql.DB, output string) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.Style("Time", xlsxgraft.StyleFormat{NumberFormat: new("yyyy-mm-dd hh:mm")}); err != nil {
			return err
		}
		if err := session.AddSheet("Orders", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		if err := session.Rows("Orders", xlsxgraft.RowsOf([]any{"Item", "Ordered at", "Total"}), xlsxgraft.RowsOptions{}); err != nil {
			return err
		}
		records, err := db.QueryContext(ctx, "SELECT item, ordered_at, total FROM orders ORDER BY id")
		if err != nil {
			return err
		}
		defer records.Close()
		return session.Rows("Orders", func(yield func(xlsxgraft.WriteRow, error) bool) {
			for records.Next() {
				var item string
				var orderedAt time.Time
				var total sql.NullFloat64
				if err := records.Scan(&item, &orderedAt, &total); err != nil {
					yield(xlsxgraft.WriteRow{}, err)
					return
				}
				cells := []any{item, orderedAt, nil}
				if total.Valid {
					cells[2] = total.Float64
				}
				if !yield(xlsxgraft.WriteRow{Cells: cells}, nil) {
					return
				}
			}
			if err := records.Err(); err != nil {
				yield(xlsxgraft.WriteRow{}, err)
			}
		}, xlsxgraft.RowsOptions{Columns: []xlsxgraft.Column{{}, {Style: new("Time")}}})
	})
	if err != nil {
		return err
	}
	return failure(result)
}

// editReport changes the workbook of createReport and writes it to output.
func editReport(ctx context.Context, writer *xlsxgraft.Writer, input, output string) error {
	result, err := writer.Open(ctx, input, output, xlsxgraft.WriteOpenOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.Style("Money", xlsxgraft.StyleFormat{NumberFormat: new("#,##0.00")}); err != nil {
			return err
		}
		if err := session.Cell("Report", "C2", 1300, xlsxgraft.CellOptions{}); err != nil {
			return err
		}
		if err := session.StyleCell("Report", "C4", "Money", xlsxgraft.StyleCellOptions{}); err != nil {
			return err
		}
		return session.AppendRows("Report", xlsxgraft.RowsOf([]any{"Checked", true}), xlsxgraft.RowsOptions{})
	})
	if err != nil {
		return err
	}
	return failure(result)
}

// addSales writes a sheet with a table, a link and a note to the file output.
func addSales(ctx context.Context, writer *xlsxgraft.Writer, output string) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.AddSheet("Sales", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		if err := session.AddTable("Sales", "Sales", "A1", []string{"Item", "Amount"}, xlsxgraft.TableOptions{}); err != nil {
			return err
		}
		if err := session.Rows("Sales", xlsxgraft.RowsOf([]any{"tea", 3}, []any{"coffee", 5}), xlsxgraft.RowsOptions{}); err != nil {
			return err
		}
		link := xlsxgraft.HyperlinkOptions{URL: new("https://example.com/tea"), Tooltip: new("About tea")}
		if err := session.Hyperlink("Sales", "A2", link); err != nil {
			return err
		}
		return session.Note("Sales", "B2", "Check the amounts", xlsxgraft.NoteOptions{Author: new("Kim")})
	})
	if err != nil {
		return err
	}
	return failure(result)
}

// copyRows writes the rows of the first sheet of input to a new workbook.
func copyRows(ctx context.Context, writer *xlsxgraft.Writer, input, output string) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.AddSheet("Copy", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		read, err := xlsxgraft.Open(ctx, input, func(book *xlsxgraft.Book) (any, error) {
			rows := book.SheetAt(0).Rows()
			defer rows.Close()
			return nil, session.Rows("Copy", func(yield func(xlsxgraft.WriteRow, error) bool) {
				for rows.Next() {
					row := rows.Row()
					if !yield(xlsxgraft.WriteRow{Number: &row.Number, Cells: row.Values}, nil) {
						return
					}
				}
				if err := rows.Err(); err != nil {
					yield(xlsxgraft.WriteRow{}, err)
				}
			}, xlsxgraft.RowsOptions{})
		})
		if err != nil {
			return err
		}
		return failure(read)
	})
	if err != nil {
		return err
	}
	return failure(result)
}

// download answers a request with a new workbook.
func download(writer *xlsxgraft.Writer) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		result, err := writer.CreateBytes(r.Context(), xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
			if err := session.AddSheet("Data", xlsxgraft.AddSheetOptions{}); err != nil {
				return err
			}
			return session.Rows("Data", xlsxgraft.RowsOf([]any{"a", 1}, []any{"b", 2}), xlsxgraft.RowsOptions{})
		})
		if err == nil {
			err = failure(result)
		}
		if err != nil {
			log.Print(err)
			http.Error(w, "the workbook could not be made", http.StatusInternalServerError)
			return
		}
		w.Header().Set("Content-Type", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
		w.Header().Set("Content-Disposition", `attachment; filename="data.xlsx"`)
		if _, err := w.Write(result.Value.Workbook); err != nil {
			log.Print(err)
		}
	}
}

// createDays writes days, each like "2026-01-15", and names the one refused.
func createDays(ctx context.Context, writer *xlsxgraft.Writer, output string, days []string) error {
	var rows [][]any
	for _, day := range days {
		rows = append(rows, []any{day})
	}
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.Style("Day", xlsxgraft.StyleFormat{NumberFormat: new("yyyy-mm-dd")}); err != nil {
			return err
		}
		if err := session.AddSheet("Days", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		columns := []xlsxgraft.Column{{Type: new("date"), Style: new("Day")}}
		return session.Rows("Days", xlsxgraft.RowsOf(rows...), xlsxgraft.RowsOptions{Columns: columns})
	})
	if err != nil {
		return err
	}
	if result.Value != nil && result.Value.Stop != nil && result.Value.Stop.Item != nil {
		return fmt.Errorf("the day %q: %w", days[*result.Value.Stop.Item], failure(result))
	}
	return failure(result)
}

// writeReadings writes what comes through readings until it is closed.
func writeReadings(ctx context.Context, writer *xlsxgraft.Writer, output string, readings <-chan float64) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		if err := session.AddSheet("Readings", xlsxgraft.AddSheetOptions{}); err != nil {
			return err
		}
		return session.Rows("Readings", func(yield func(xlsxgraft.WriteRow, error) bool) {
			for {
				select {
				case <-ctx.Done():
					yield(xlsxgraft.WriteRow{}, ctx.Err())
					return
				case reading, open := <-readings:
					if !open || !yield(xlsxgraft.WriteRow{Cells: []any{reading}}, nil) {
						return
					}
				}
			}
		}, xlsxgraft.RowsOptions{})
	})
	if err != nil {
		return err
	}
	return failure(result)
}

type order struct {
	Item string
	Paid bool
}

// splitOrders writes the paid orders to one sheet and the others to another.
// fetch gives one page of orders, and none after the last page.
func splitOrders(ctx context.Context, writer *xlsxgraft.Writer, output string, fetch func(ctx context.Context, page int) ([]order, error)) error {
	result, err := writer.Create(ctx, output, xlsxgraft.WriteCreateOptions{}, func(session *xlsxgraft.WriteSession) error {
		for _, sheet := range []string{"Paid", "Unpaid"} {
			if err := session.AddSheet(sheet, xlsxgraft.AddSheetOptions{}); err != nil {
				return err
			}
		}
		for page := 1; !session.Stopped(); page++ {
			orders, err := fetch(ctx, page)
			if err != nil {
				return err
			}
			if len(orders) == 0 {
				return nil
			}
			var paid, unpaid [][]any
			for _, o := range orders {
				if o.Paid {
					paid = append(paid, []any{o.Item})
				} else {
					unpaid = append(unpaid, []any{o.Item})
				}
			}
			if err := session.Rows("Paid", xlsxgraft.RowsOf(paid...), xlsxgraft.RowsOptions{}); err != nil {
				return err
			}
			if err := session.Rows("Unpaid", xlsxgraft.RowsOf(unpaid...), xlsxgraft.RowsOptions{}); err != nil {
				return err
			}
		}
		return nil
	})
	if err != nil {
		return err
	}
	return failure(result)
}

// runOps writes the ops that input holds, JSON objects one after the other.
func runOps(session *xlsxgraft.WriteSession, input io.Reader) error {
	ops := json.NewDecoder(input)
	ops.UseNumber()
	for {
		var op map[string]any
		if err := ops.Decode(&op); err == io.EOF {
			return nil
		} else if err != nil {
			return err
		}
		if err := session.RawOp(op); err != nil {
			return err
		}
	}
}
