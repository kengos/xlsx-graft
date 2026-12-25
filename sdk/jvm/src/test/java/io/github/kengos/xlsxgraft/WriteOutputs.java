// The accessors of a write session's value and of its child types, compared with the values a test
// gives. The types have no equals, so each is compared as the list of what its accessors return.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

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

  /** What {@link #assertOutput} expects of one sheet. */
  static List<Object> sheet(
      String name, boolean added, Integer firstRow, Integer lastRow, String rowsOp) {
    return Arrays.<Object>asList(name, added, firstRow, lastRow, rowsOp);
  }
}
