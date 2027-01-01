// The code of the five ```java blocks of ../../../../../README.md § Writing a
// workbook. CheckInstalledJar runs the code against the published jar.
// ReadmeTest checks that the non-empty lines of each block, trimmed, equal the
// non-empty lines, trimmed, between that block's "Begin" and "End" comments in
// this file. The `import` lines of the five blocks are the `import` lines at
// the top of this file, outside those comments.

import io.github.kengos.xlsxgraft.Cell;
import io.github.kengos.xlsxgraft.Diagnostic;
import io.github.kengos.xlsxgraft.HyperlinkOptions;
import io.github.kengos.xlsxgraft.Result;
import io.github.kengos.xlsxgraft.StyleFormat;
import io.github.kengos.xlsxgraft.WriteCreateOptions;
import io.github.kengos.xlsxgraft.WriteOpenOptions;
import io.github.kengos.xlsxgraft.WriteOutput;
import io.github.kengos.xlsxgraft.Writer;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.time.Instant;
import java.time.LocalDate;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.stream.Stream;

final class ReadmeWriting {

  private ReadmeWriting() {}

  static Result<WriteOutput> create() {
    // Begin: README.md § Writing a workbook, code block 1
    Writer writer = new Writer();
    Result<WriteOutput> result =
        writer.create(
            Paths.get("out.xlsx"),
            WriteCreateOptions.none()
                .defaultFont("Yu Gothic", 11)
                .defaultRowHeight(20)
                .modified(Instant.now()),
            session -> {
              session.style(
                  "Head", StyleFormat.none().font(Collections.singletonMap("bold", true)));
              session.style("Day", StyleFormat.none().numberFormat("yyyy/mm/dd"));
              session.addSheet("Report");
              session.rows(
                  "Report",
                  Arrays.asList(
                      new Object[] {
                        Cell.string("Item", "Head"),
                        Cell.string("Day", "Head"),
                        Cell.string("Total", "Head")
                      },
                      new Object[] {"a", LocalDate.of(2026, 1, 15), 1},
                      new Object[] {"b", LocalDate.of(2026, 1, 16), 2}),
                  Arrays.asList(Collections.emptyMap(), Collections.singletonMap("style", "Day")));
              session.cell("Report", "C4", Cell.formula("SUM(C2:C3)", 3), "Head");
              session.columnWidth("Report", "B", 12);
              session.freezePanes("Report", 1, null);
            });
    System.out.println(result.success() ? "saved" : "not saved");
    for (Diagnostic d : result.diagnostics()) {
      System.err.println(d.severity() + " " + d.code() + ": " + d.message());
    }
    if (result.error() != null) {
      System.err.println(result.error().code() + ": " + result.error().message());
    }
    // End: README.md § Writing a workbook, code block 1

    return result;
  }

  static Result<WriteOutput> open(Writer writer) {
    // Begin: README.md § Writing a workbook, code block 2
    Result<WriteOutput> edited =
        writer.open(
            Paths.get("out.xlsx"),
            Paths.get("edited.xlsx"),
            WriteOpenOptions.none().modified(Instant.now()),
            session -> {
              session.style("Total", StyleFormat.none().numberFormat("#,##0"));
              session.cell("Report", "C2", 4200);
              session.styleCell("Report", "C4", "Total");
            });
    // End: README.md § Writing a workbook, code block 2

    return edited;
  }

  static Result<WriteOutput> importStream(Writer writer) throws java.io.IOException {
    // Begin: README.md § Writing a workbook, code block 3
    Result<WriteOutput> imported =
        writer.create(
            Paths.get("imported.xlsx"),
            session -> {
              session.addSheet("Items");
              try (Stream<String> lines = Files.lines(Paths.get("items.csv"))) {
                session.rows(
                    "Items",
                    lines
                        .map(line -> line.split(","))
                        .map(fields -> new Object[] {fields[0], Integer.valueOf(fields[1])}));
              }
            });
    // End: README.md § Writing a workbook, code block 3

    return imported;
  }

  static Result<WriteOutput> refused(Writer writer) {
    // Begin: README.md § Writing a workbook, code block 4
    List<String> days = Arrays.asList("2026-01-15", "2026/01/16");
    Result<WriteOutput> refused =
        writer.create(
            Paths.get("refused.xlsx"),
            session -> {
              session.addSheet("Days");
              session.rows(
                  "Days",
                  days.stream().map(day -> new Object[] {day}),
                  Collections.singletonList(Collections.singletonMap("type", "date")));
            });
    for (Diagnostic d : refused.diagnostics()) {
      System.err.println(d.severity() + " " + d.code() + ": " + d.message());
    }
    WriteOutput output = refused.value();
    if (output != null && output.stop() != null) {
      System.err.println("stopped at call " + output.stop().call());
      Integer item = output.stop().item();
      if (item != null) {
        System.err.println("the row of " + days.get(item));
      }
    }
    // End: README.md § Writing a workbook, code block 4

    return refused;
  }

  static Result<WriteOutput> linked(Writer writer) {
    // Begin: README.md § Writing a workbook, code block 5
    Result<WriteOutput> linked =
        writer.create(
            Paths.get("linked.xlsx"),
            session -> {
              session.addSheet("Report");
              session.addTable("Report", "Sales", "A1", Arrays.asList("Item", "Total"));
              session.cell("Report", "D1", "Guide");
              session.rows("Report", Arrays.asList(new Object[] {"a", 1}, new Object[] {"b", 2}));
              session.hyperlink(
                  "Report", "D1", HyperlinkOptions.none().url("https://example.com/guide"));
              session.note("Report", "B2", "Check this", "Kim");
            });
    // End: README.md § Writing a workbook, code block 5

    return linked;
  }
}
