// The Result of a write session, made from a status and a result's JSON written in the test.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriteOutputs.assertOutput;
import static io.github.kengos.xlsxgraft.WriteOutputs.sheet;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class WriteReportTest {

  private static final byte[] WORKBOOK = {'P', 'K'};

  private static final String WARNING = record("c", "warn", "m", "{\"line\":2}");

  private static final List<List<Object>> NO_SHEETS = Collections.emptyList();
  private static final List<Diagnostic> NONE = Collections.emptyList();

  @Test
  void anOkResultSucceedsWithAValueHoldingTheWorkbookAndEveryKeyOfTheResult() {
    Result<WriteOutput> result =
        report(
            "{\"ok\":true,\"error\":null,\"diagnostics\":["
                + WARNING
                + "],\"sheets\":["
                + "{\"name\":\"New\",\"added\":true,\"firstRow\":1,\"lastRow\":3,\"rowsOp\":null},"
                + "{\"name\":\"Data\",\"added\":false,\"firstRow\":4,\"lastRow\":5,"
                + "\"rowsOp\":\"appendRows\"}],"
                + "\"stylesPart\":{\"cellFormats\":3,\"cellFormatsAdded\":2},"
                + "\"carriedDiagnostics\":["
                + record("d", "error", "n", "{\"line\":9}")
                + "]}");

    assertResult(result, true, null, Collections.singletonList(reported("c", "warn", "m", 2L)));
    assertOutput(
        result.value(),
        "PK",
        Arrays.asList(sheet("New", true, 1, 3, null), sheet("Data", false, 4, 5, "appendRows")),
        Arrays.<Object>asList(3, 2),
        Collections.singletonList(reported("d", "error", "n", 9L)),
        null);
  }

  @Test
  void anOkResultWithNoStylesPartHasAValueWhoseStylesPartIsNull() {
    Result<WriteOutput> result = report(json(true, "null", ""));

    assertResult(result, true, null, NONE);
    assertOutput(result.value(), "PK", NO_SHEETS, null, NONE, null);
  }

  @Test
  void aResultThatIsNotOkFailsWithItsErrorAndAValueWithNoWorkbook() {
    Result<WriteOutput> result =
        report(json(false, "{\"code\":\"io\",\"message\":\"gone\",\"detail\":null}", ""));

    assertResult(result, false, new Diagnostic("io", "error", "gone"), NONE);
    assertOutput(result.value(), null, NO_SHEETS, null, NONE, null);
  }

  @Test
  void stopIsTheCallThatWroteTheLineOfTheFirstErrorDiagnostic() {
    Result<WriteOutput> result =
        report(
            json(
                false,
                "null",
                WARNING
                    + ","
                    + record("e", "error", "m", "{\"line\":4}")
                    + ","
                    + record("f", "error", "o", "{\"line\":5}")),
            null,
            10,
            11,
            12,
            13);

    assertResult(
        result,
        false,
        null,
        Arrays.asList(
            reported("c", "warn", "m", 2L),
            reported("e", "error", "m", 4L),
            reported("f", "error", "o", 5L)));
    assertOutput(result.value(), null, NO_SHEETS, null, NONE, Arrays.<Object>asList(12, null));
  }

  @Test
  void theItemOfStopIsTheFirstElementOfTheLinePlusTheRowOfThePointer() {
    assertStop("\"/rows/3/cells/0\"", 10, 13);
    assertStop("\"/rows/3\"", 10, 13);
    assertStop("\"/rows/0\"", 10, 10);
  }

  @Test
  void theItemOfStopIsNullForAPointerToNoElementOfTheRowsAndForALineWithNoFirstElement() {
    for (String pointer :
        new String[] {
          "\"/rowsX/1\"",
          "\"/rows/\"",
          "\"/rows/\u0663\"",
          "\"/rows/3x\"",
          "\"/x/rows/3\"",
          "\"/columns/0\"",
          "\"/rows/1234567890\"",
          "5"
        }) {
      assertStop(pointer, 10, null);
    }
    assertStop(null, 10, null);
    assertStop("\"/rows/3\"", null, null);
  }

  // The stop of an error diagnostic on a line that call 4 wrote, whose first row is the element
  // `firstItem`. `pointer` is the JSON of the diagnostic's pointer, or null for no pointer.
  private static void assertStop(String pointer, Integer firstItem, Integer item) {
    String location = pointer == null ? "{\"line\":1}" : "{\"line\":1,\"pointer\":" + pointer + "}";
    Result<WriteOutput> result =
        WriteReport.call(
            new WriteHandle.Finished(
                0,
                json(false, "null", record("e", "error", "m", location))
                    .getBytes(StandardCharsets.UTF_8),
                null,
                1,
                Collections.singletonList(4),
                Collections.singletonList(firstItem)));

    assertOutput(result.value(), null, NO_SHEETS, null, NONE, Arrays.<Object>asList(4, item));
  }

  @Test
  void stopIsNullForAnErrorDiagnosticWithNoLine() {
    Result<WriteOutput> result = report(json(false, "null", record("e", "error", "m", "{}")), 7, 8);

    assertResult(
        result, false, null, Collections.singletonList(diagnostic("e", "error", "m", map())));
    assertOutput(result.value(), null, NO_SHEETS, null, NONE, null);
  }

  @Test
  void stopIsNullForALineThatNoCallWroteAndForALineOutsideTheChunkTheSessionEndedIn() {
    for (long line : new long[] {1, 3}) {
      Result<WriteOutput> result =
          report(
              json(false, "null", record("e", "error", "m", "{\"line\":" + line + "}")), null, 8);

      assertResult(
          result, false, null, Collections.singletonList(reported("e", "error", "m", line)));
      assertOutput(result.value(), null, NO_SHEETS, null, NONE, null);
    }
  }

  @Test
  void jsonThatCannotBeReadFailsWithDiagnosticsUnreadableAndNoValue() {
    String sheets = "\"sheets\":[],";
    String styles = "\"stylesPart\":null,";
    String carried = "\"carriedDiagnostics\":[]";
    String head = "{\"ok\":true,\"error\":null,\"diagnostics\":[],";

    assertUnreadable("not json", "unexpected n in the JSON at 0");
    assertUnreadable(head + styles + carried + "}", "no `sheets`");
    assertUnreadable(head + sheets + carried + "}", "no `stylesPart`");
    assertUnreadable(head + sheets + "\"stylesPart\":null}", "no `carriedDiagnostics`");
    assertUnreadable(
        "{\"error\":null,\"diagnostics\":[]," + sheets + styles + carried + "}", "no `ok`");
    assertUnreadable(
        "{\"ok\":null,\"error\":null,\"diagnostics\":[]," + sheets + styles + carried + "}",
        "`ok` is null, not a Boolean");
    assertUnreadable(
        head
            + "\"sheets\":[{\"name\":null,\"added\":true,\"firstRow\":null,\"lastRow\":null,"
            + "\"rowsOp\":null}],"
            + styles
            + carried
            + "}",
        "`name` is null, not a String");
    assertUnreadable(
        head
            + "\"sheets\":[{\"name\":\"S\",\"added\":true,\"firstRow\":2147483648,"
            + "\"lastRow\":null,\"rowsOp\":null}],"
            + styles
            + carried
            + "}",
        "`firstRow` is 2147483648, beyond an int");
    assertUnreadable(
        json(false, "null", record("e", "error", "m", "{\"line\":\"x\"}")),
        "`line` is a String, not a Long");
  }

  @Test
  void aStatusThatIsNotOkHasNoValue() {
    assertFailedWithNoValue(
        WriteReport.call(finished(2, "{}")),
        new Diagnostic("panic", "error", "the engine panicked; the call did not complete"));
  }

  @Test
  void theStatusInvalidArgThrowsXlsxGraftException() {
    XlsxGraftException error =
        assertThrows(XlsxGraftException.class, () -> WriteReport.call(finished(4, "{}")));

    assertEquals(
        "the engine refused a call this package built (status 4): a bug of the package",
        error.getMessage());
  }

  @Test
  void aSessionThatDidNotStartFailsWithTheEnginesMessageForIoAndTheStatusOtherwise() {
    assertFailedWithNoValue(
        WriteReport.notStarted(3, "no thread", null), new Diagnostic("io", "error", "no thread"));
    assertFailedWithNoValue(
        WriteReport.notStarted(2, null, null),
        new Diagnostic("panic", "error", "the engine panicked; the call did not complete"));
    assertThrows(XlsxGraftException.class, () -> WriteReport.notStarted(4, null, null));
  }

  private static void assertUnreadable(String json, String why) {
    assertFailedWithNoValue(
        report(json),
        new Diagnostic(
            "diagnostics_unreadable", "error", "the engine's result could not be read: " + why));
  }

  private static void assertFailedWithNoValue(Result<WriteOutput> result, Diagnostic error) {
    assertResult(result, false, error, NONE);
    assertNull(result.value());
  }

  private static void assertResult(
      Result<WriteOutput> result, boolean success, Diagnostic error, List<Diagnostic> diagnostics) {
    if (success) {
      assertTrue(result.success());
      assertFalse(result.failed());
    } else {
      assertFalse(result.success());
      assertTrue(result.failed());
    }
    assertEquals(error, result.error());
    assertEquals(diagnostics, result.diagnostics());
  }

  // The JSON of one diagnostic.
  private static String record(String code, String severity, String message, String location) {
    return "{\"code\":\""
        + code
        + "\",\"severity\":\""
        + severity
        + "\",\"message\":\""
        + message
        + "\",\"args\":{},\"location\":"
        + location
        + ",\"decidedBy\":null,\"fix\":null}";
  }

  // A result's JSON with no sheet, styles part or carried diagnostic.
  private static String json(boolean ok, String error, String diagnostics) {
    return "{\"ok\":"
        + ok
        + ",\"error\":"
        + error
        + ",\"diagnostics\":["
        + diagnostics
        + "],\"sheets\":[],\"stylesPart\":null,\"carriedDiagnostics\":[]}";
  }

  private static Diagnostic reported(String code, String severity, String message, long line) {
    return diagnostic(code, severity, message, map("line", line));
  }

  private static Diagnostic diagnostic(
      String code, String severity, String message, Map<String, Object> location) {
    return new Diagnostic(code, severity, message, map(), location, null, null);
  }

  private static Map<String, Object> map(Object... entries) {
    return WriterTest.map(entries);
  }

  // `numbers` are the call numbers of the lines 1, 2, ... of the chunk the engine ended the session
  // in; null is a line the SDK wrote itself (create, open or save).
  private static Result<WriteOutput> report(String json, Integer... numbers) {
    return WriteReport.call(finished(0, json, numbers));
  }

  private static WriteHandle.Finished finished(int status, String json, Integer... numbers) {
    return new WriteHandle.Finished(
        status,
        json.getBytes(StandardCharsets.UTF_8),
        WORKBOOK,
        1,
        Arrays.asList(numbers),
        Arrays.asList(new Integer[numbers.length]));
  }
}
