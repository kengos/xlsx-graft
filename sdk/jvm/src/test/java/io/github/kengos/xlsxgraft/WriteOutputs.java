// The accessors of a write session's value and of its child types, compared with the values a test
// gives. The types have no equals, so each is compared as the list of what its accessors return.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;

final class WriteOutputs {

  private WriteOutputs() {}

  /**
   * Compares every accessor of {@code output}.
   *
   * @param workbook the first two bytes of the workbook as text, or null for no workbook
   * @param sheets one {@link #sheet} for each sheet
   * @param stylesPart the cell formats and the cell formats added, or null
   * @param carried the carried diagnostics
   * @param stop the call and the item, or null
   */
  static void assertOutput(
      WriteOutput output,
      String workbook,
      List<List<Object>> sheets,
      List<Object> stylesPart,
      List<Diagnostic> carried,
      List<Object> stop) {
    byte[] bytes = output.workbook();
    assertEquals(
        workbook, bytes == null ? null : new String(bytes, 0, 2, StandardCharsets.US_ASCII));
    List<List<Object>> listed = new ArrayList<>();
    for (WriteOutputSheet sheet : output.sheets()) {
      listed.add(
          sheet(sheet.name(), sheet.added(), sheet.firstRow(), sheet.lastRow(), sheet.rowsOp()));
    }
    assertEquals(sheets, listed);
    WriteOutputStylesPart styles = output.stylesPart();
    assertEquals(
        stylesPart,
        styles == null
            ? null
            : Arrays.<Object>asList(styles.cellFormats(), styles.cellFormatsAdded()));
    assertEquals(carried, output.carriedDiagnostics());
    WriteOutputStop stopped = output.stop();
    assertEquals(
        stop, stopped == null ? null : Arrays.<Object>asList(stopped.call(), stopped.item()));
  }

  /**
   * Asserts that a session that writes to memory succeeded with no diagnostic, no error, no carried
   * diagnostic and no stop, and that its output holds a workbook, the sheets {@code sheets} and a
   * styles part with {@code cellFormats} cell formats, {@code added} of them added.
   */
  static void assertSaved(
      Result<WriteOutput> result, List<List<Object>> sheets, int cellFormats, int added) {
    assertEquals(Collections.<Diagnostic>emptyList(), result.diagnostics());
    assertNull(result.error());
    assertTrue(result.success());
    assertFalse(result.failed());
    assertOutput(
        result.value(),
        "PK",
        sheets,
        Arrays.<Object>asList(cellFormats, added),
        Collections.<Diagnostic>emptyList(),
        null);
  }

  /**
   * Compares the result of a session the engine stopped at the op written by the op method call
   * numbered {@code call}, counted from 0.
   */
  static void assertRefused(Result<WriteOutput> result, Diagnostic diagnostic, int call) {
    assertRefused(result, diagnostic, call, null);
  }

  /** As {@link #assertRefused(Result, Diagnostic, int)}, with {@code item} as the stop's item. */
  static void assertRefused(
      Result<WriteOutput> result, Diagnostic diagnostic, int call, Integer item) {
    assertEquals(Collections.singletonList(diagnostic), result.diagnostics());
    assertNull(result.error());
    assertFalse(result.success());
    assertTrue(result.failed());
    assertOutput(
        result.value(),
        null,
        Collections.<List<Object>>emptyList(),
        null,
        Collections.<Diagnostic>emptyList(),
        Arrays.<Object>asList(call, item));
  }

  /** A diagnostic of the severity {@code error} with no {@code decidedBy} and no {@code fix}. */
  static Diagnostic error(
      String code, String message, Map<String, Object> args, Map<String, Object> location) {
    return new Diagnostic(code, "error", message, args, location, null, null);
  }

  /** The public methods {@code type} declares, as {@code Method.toGenericString}, sorted. */
  static List<String> publicMethods(Class<?> type) {
    List<String> methods = new ArrayList<>();
    for (Method method : type.getDeclaredMethods()) {
      if (Modifier.isPublic(method.getModifiers()) && !method.isSynthetic()) {
        methods.add(method.toGenericString().replace("io.github.kengos.xlsxgraft.", ""));
      }
    }
    Collections.sort(methods);
    return methods;
  }

  /** What {@link #assertOutput} expects of one sheet. */
  static List<Object> sheet(
      String name, boolean added, Integer firstRow, Integer lastRow, String rowsOp) {
    return Arrays.<Object>asList(name, added, firstRow, lastRow, rowsOp);
  }
}
