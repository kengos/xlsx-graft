// The Result of a write session, made from a status and a result's JSON written in the test.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.Collections;
import org.junit.jupiter.api.Test;

class WriteReportTest {

  private static final byte[] WORKBOOK = {'P', 'K'};

  @Test
  void aResultThatIsOkIsASuccessWhoseValueHoldsTheWorkbook() {
    Result<WriteOutput> result = report(0, "{\"ok\":true,\"error\":null,\"diagnostics\":[]}");

    assertTrue(result.success());
    assertFalse(result.failed());
    assertNull(result.error());
    assertEquals(Collections.<Diagnostic>emptyList(), result.diagnostics());
    assertArrayEquals(WORKBOOK, result.value().workbook());
    assertEmpty(result.value());
  }

  @Test
  void aResultThatIsNotOkIsAFailureWhoseValueHoldsNothing() {
    Result<WriteOutput> result =
        report(
            0,
            "{\"ok\":false,\"error\":{\"code\":\"io\",\"message\":\"gone\"},\"diagnostics\":[]}");

    assertFalse(result.success());
    assertTrue(result.failed());
    assertEquals(new Diagnostic("io", "error", "gone"), result.error());
    assertEquals(Collections.<Diagnostic>emptyList(), result.diagnostics());
    assertNull(result.value().workbook());
    assertEmpty(result.value());
  }

  @Test
  void aResultThatCannotBeReadHasNoValue() {
    Result<WriteOutput> result = report(0, "not json");

    assertFalse(result.success());
    assertTrue(result.failed());
    assertNull(result.value());
    assertEquals(Collections.<Diagnostic>emptyList(), result.diagnostics());
    assertEquals(
        new Diagnostic(
            "diagnostics_unreadable",
            "error",
            "the engine's result could not be read: unexpected n in the JSON at 0"),
        result.error());
  }

  @Test
  void aStatusThatIsNotOkHasNoValue() {
    Result<WriteOutput> result = report(2, "{}");

    assertFailedWithNoValue(
        result, new Diagnostic("panic", "error", "the engine panicked; the call did not complete"));
  }

  @Test
  void aSessionThatDidNotStartFailsWithTheEnginesMessageForIoAndTheStatusOtherwise() {
    assertFailedWithNoValue(
        WriteReport.notStarted(3, "no thread"), new Diagnostic("io", "error", "no thread"));
    assertFailedWithNoValue(
        WriteReport.notStarted(2, null),
        new Diagnostic("panic", "error", "the engine panicked; the call did not complete"));
    assertThrows(XlsxGraftException.class, () -> WriteReport.notStarted(4, null));
  }

  private static void assertFailedWithNoValue(Result<WriteOutput> result, Diagnostic error) {
    assertFalse(result.success());
    assertTrue(result.failed());
    assertNull(result.value());
    assertEquals(Collections.<Diagnostic>emptyList(), result.diagnostics());
    assertEquals(error, result.error());
  }

  private static void assertEmpty(WriteOutput value) {
    assertTrue(value.sheets().isEmpty());
    assertNull(value.stylesPart());
    assertTrue(value.carriedDiagnostics().isEmpty());
    assertNull(value.stop());
  }

  private static Result<WriteOutput> report(int status, String json) {
    return WriteReport.call(
        new WriteHandle.Finished(
            status,
            json.getBytes(StandardCharsets.UTF_8),
            WORKBOOK,
            0,
            Collections.<Integer>emptyList()));
  }
}
