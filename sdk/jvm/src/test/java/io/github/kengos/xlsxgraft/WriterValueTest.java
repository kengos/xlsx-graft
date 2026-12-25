// The value of the result of a write session, and where the session stopped, from Writer's public
// entry points over the real engine.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriteOutputs.assertOutput;
import static io.github.kengos.xlsxgraft.WriteOutputs.sheet;
import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class WriterValueTest {

  private static final List<List<Object>> NO_SHEETS = Collections.emptyList();
  private static final List<Diagnostic> NONE = Collections.emptyList();

  @TempDir Path dir;

  private final Writer writer = new Writer();

  @Test
  void theValueNamesTheSheetsAndTheRowsWrittenAndCountsTheCellFormats() {
    Result<WriteOutput> result =
        writer.create(
            dir.resolve("out.xlsx"),
            session -> {
              session.rawOp(addSheet("Sheet1"));
              session.rawOp(rows("rows", "Sheet1"));
            });

    assertResult(result, true, NONE);
    assertOutput(
        result.value(),
        null,
        Collections.singletonList(sheet("Sheet1", true, 1, 1, null)),
        Arrays.<Object>asList(1, 0),
        NONE,
        null);
  }

  @Test
  void theValueOfASessionInMemoryHoldsTheWorkbook() {
    Result<WriteOutput> created = writer.createBytes(session -> session.rawOp(addSheet("Sheet1")));
    Result<WriteOutput> opened =
        writer.openBytes(
            created.value().workbook(), session -> session.rawOp(rows("appendRows", "Sheet1")));

    assertResult(created, true, NONE);
    assertOutput(
        created.value(),
        "PK",
        Collections.singletonList(sheet("Sheet1", true, null, null, null)),
        Arrays.<Object>asList(1, 0),
        NONE,
        null);
    assertResult(opened, true, NONE);
    assertOutput(
        opened.value(),
        "PK",
        Collections.singletonList(sheet("Sheet1", false, 1, 1, "appendRows")),
        Arrays.<Object>asList(1, 0),
        NONE,
        null);
    try (Book book = XlsxReader.openBytes(opened.value().workbook())) {
      assertEquals("Sheet1", book.sheets().get(0).name());
    }
  }

  @Test
  void aSheetTheWorkbookHadHasAddedFalseAndTheRowOpThatNamedIt() {
    Result<WriteOutput> result =
        writer.open(
            Repo.ROOT.resolve("fixtures/table.xlsx"),
            dir.resolve("out.xlsx"),
            session -> session.rawOp(rows("appendRows", "Data")));

    assertResult(result, true, NONE);
    assertOutput(
        result.value(),
        null,
        Collections.singletonList(sheet("Data", false, 6, 6, "appendRows")),
        Arrays.<Object>asList(1, 0),
        NONE,
        null);
  }

  @Test
  void stopCountsTheCallsFrom0IncludingACallThatThrew() {
    Result<WriteOutput> first = writer.createBytes(session -> session.rawOp(map("op", "addSheet")));
    Result<WriteOutput> second =
        writer.createBytes(
            session -> {
              session.rawOp(addSheet("Sheet1"));
              session.rawOp(map("op", "addSheet"));
              session.rawOp(addSheet("Sheet2"));
            });
    Result<WriteOutput> afterAThrow =
        writer.createBytes(
            session -> {
              assertThrows(
                  IllegalArgumentException.class, () -> session.rawOp(map("v", Double.NaN)));
              session.rawOp(map("op", "addSheet"));
            });

    assertStopped(first, 2, 0);
    assertStopped(second, 3, 1);
    assertStopped(afterAThrow, 2, 1);
  }

  @Test
  void stopIsNullWhenTheEngineStoppedAtTheCreateLine() {
    VerifyRules rules = VerifyRules.none().allowFunctions(Arrays.asList(repeat('A', 1 << 20)));

    Result<WriteOutput> result =
        writer.createBytes(
            WriteCreateOptions.none().rules(rules), session -> session.rawOp(addSheet("Sheet1")));

    assertFailedWithNoStop(
        result, tooLarge("the line is longer than the 1048576 bytes an op may take", "1048576", 1));
  }

  @Test
  void stopIsNullWhenTheEngineStoppedAtTheSaveLine() {
    Writer limited = new Writer(map("maxOpsLineBytes", 40));

    Result<WriteOutput> result =
        limited.createBytes(
            WriteCreateOptions.none()
                .created(Instant.parse("2026-01-02T03:04:05Z"))
                .modified(Instant.parse("2026-02-03T04:05:06Z")),
            session -> session.rawOp(addSheet("Sheet1")));

    assertFailedWithNoStop(
        result, tooLarge("the line is longer than the 40 bytes an op may take", "40", 3));
  }

  @Test
  void stopIsNullForAFaultTheEngineFindsWhenTheSessionEnds() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.rawOp(addSheet("Sheet1"));
              session.rawOp(map("op", "merge", "sheet", "Sheet1", "range", "A1:B2"));
              session.rawOp(map("op", "merge", "sheet", "Sheet1", "range", "B2:C3"));
            });

    assertFailedWithNoStop(
        result,
        new Diagnostic(
            "op_refused",
            "error",
            "the range overlaps the range `A1:B2`, which is merged before it",
            map("reason", "merge_overlap", "op", "merge", "hint", "A1:B2"),
            map("line", 4L, "pointer", "/range"),
            null,
            null));
  }

  @Test
  void stopIsNullWhenTheWorkbookWrittenFailsVerification() {
    List<Boolean> stopped = new ArrayList<>();

    Result<WriteOutput> result =
        writer.createBytes(
            WriteCreateOptions.none()
                .rules(VerifyRules.none().targets(Arrays.asList("excel 2016"))),
            session -> {
              session.rawOp(addSheet("Sheet1"));
              session.rawOp(
                  map("op", "cell", "sheet", "Sheet1", "at", "A1", "formula", "SEQUENCE(3)"));
              stopped.add(session.stopped());
            });

    assertEquals(Arrays.asList(false), stopped);
    assertFailedWithNoStop(
        result,
        new Diagnostic(
            "target_function_unsupported",
            "error",
            "a formula calls SEQUENCE; targets lists excel versions that lack it (2016); where it"
                + " is missing, if it is, the formula evaluates to #NAME?; 1 time(s), the first"
                + " here",
            map(
                "name", "SEQUENCE",
                "app", "excel",
                "unsupported", "2016",
                "unverified", "",
                "requires", "",
                "fallback", "name_error",
                "count", 1L),
            map("part", "/xl/worksheets/sheet2.xml", "place", "A1"),
            map("kind", "template"),
            map(
                "in",
                "workbook",
                "text",
                "call a function other than SEQUENCE so the workbook works in excel")),
        new Diagnostic(
            "target_feature_unsupported",
            "error",
            "the workbook uses dynamic_array; targets lists excel versions that lack it (2016);"
                + " where it is missing, if it is, it is a legacy array formula of a fixed size; in"
                + " 1 part(s), the first here",
            map(
                "name", "dynamic_array",
                "app", "excel",
                "unsupported", "2016",
                "unverified", "",
                "requires", "",
                "fallback", "legacy_array",
                "count", 1L),
            map("part", "/xl/metadata.xml"),
            map("kind", "template"),
            map(
                "in",
                "workbook",
                "text",
                "leave dynamic_array out of the workbook so it works in excel")));
  }

  @Test
  void theCarriedDiagnosticsAreTheFindingsTheInputWorkbookHadToo() throws IOException {
    byte[] input = Files.readAllBytes(Repo.ROOT.resolve("fixtures/macro.xlsm"));

    Result<WriteOutput> result = writer.openBytes(input, session -> {});

    assertResult(result, true, NONE);
    assertOutput(
        result.value(),
        "PK",
        Collections.singletonList(sheet("Sheet1", false, null, null, null)),
        Arrays.<Object>asList(1, 0),
        Arrays.asList(partDenied("/xl/workbook.xml"), partDenied("/xl/vbaProject.bin")),
        null);
  }

  private static Diagnostic partDenied(String part) {
    return new Diagnostic(
        "part_denied",
        "error",
        "the part, or a relationship it declares, holds macro content, which is denied unless the"
            + " template allows it",
        map("kind", "macro"),
        map("part", part),
        map("kind", "default"),
        map("in", "template", "list", "parts.allow", "add", "macro"));
  }

  private static void assertResult(
      Result<WriteOutput> result, boolean success, List<Diagnostic> diagnostics) {
    assertEquals(diagnostics, result.diagnostics());
    assertNull(result.error());
    if (success) {
      assertTrue(result.success());
      assertFalse(result.failed());
    } else {
      assertFalse(result.success());
      assertTrue(result.failed());
    }
  }

  // A session the engine stopped at the line `line`, written by the call numbered `call`.
  private static void assertStopped(Result<WriteOutput> result, long line, int call) {
    assertResult(
        result,
        false,
        Collections.singletonList(
            new Diagnostic(
                "op_invalid",
                "error",
                "the op has no `name`",
                map("reason", "required", "op", "addSheet", "hint", "name"),
                map("line", line, "pointer", ""),
                null,
                null)));
    assertOutput(result.value(), null, NO_SHEETS, null, NONE, Arrays.<Object>asList(call, null));
  }

  private static void assertFailedWithNoStop(
      Result<WriteOutput> result, Diagnostic... diagnostics) {
    assertResult(result, false, Arrays.asList(diagnostics));
    assertOutput(result.value(), null, NO_SHEETS, null, NONE, null);
  }

  private static Diagnostic tooLarge(String message, String limit, long line) {
    return new Diagnostic(
        "op_invalid",
        "error",
        message,
        map("reason", "too_large", "op", "", "hint", limit),
        map("line", line),
        null,
        null);
  }

  private static Map<String, Object> addSheet(String name) {
    return map("op", "addSheet", "name", name);
  }

  private static Map<String, Object> rows(String op, String sheet) {
    return map(
        "op", op, "sheet", sheet, "rows", Arrays.asList(map("cells", Arrays.asList("a", 1))));
  }

  private static String repeat(char c, int times) {
    char[] chars = new char[times];
    Arrays.fill(chars, c);
    return new String(chars);
  }
}
