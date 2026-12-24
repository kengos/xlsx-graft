// The types of a write session's value: each accessor returns the value given to the constructor.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;

class WriteOutputTest {

  @Test
  void eachAccessorReturnsTheConstructorArgumentAndTheListsCannotBeChanged() {
    byte[] workbook = {1, 2};
    WriteOutputSheet sheet = new WriteOutputSheet("A", true, 1, 3, "appendRows");
    WriteOutputStylesPart styles = new WriteOutputStylesPart(5, 2);
    Diagnostic carried = new Diagnostic("code", "warn", "message");
    WriteOutputStop stop = new WriteOutputStop(4, 7);
    List<WriteOutputSheet> sheets = new ArrayList<>(Arrays.asList(sheet));

    WriteOutput output = new WriteOutput(workbook, sheets, styles, Arrays.asList(carried), stop);
    sheets.clear();

    assertArrayEquals(new byte[] {1, 2}, output.workbook());
    assertEquals(Collections.singletonList(sheet), output.sheets());
    assertSame(styles, output.stylesPart());
    assertEquals(Collections.singletonList(carried), output.carriedDiagnostics());
    assertSame(stop, output.stop());
    assertThrows(UnsupportedOperationException.class, () -> output.sheets().clear());
    assertThrows(UnsupportedOperationException.class, () -> output.carriedDiagnostics().clear());
  }

  @Test
  void theSheetTheStylesPartAndTheStopReturnTheConstructorArguments() {
    WriteOutputSheet sheet = new WriteOutputSheet("A", true, 1, 3, "appendRows");
    WriteOutputSheet empty = new WriteOutputSheet("B", false, null, null, null);
    WriteOutputStylesPart styles = new WriteOutputStylesPart(5, 2);
    WriteOutputStop stop = new WriteOutputStop(4, 7);

    assertEquals("A", sheet.name());
    assertTrue(sheet.added());
    assertEquals(Integer.valueOf(1), sheet.firstRow());
    assertEquals(Integer.valueOf(3), sheet.lastRow());
    assertEquals("appendRows", sheet.rowsOp());
    assertEquals("B", empty.name());
    assertFalse(empty.added());
    assertNull(empty.firstRow());
    assertNull(empty.lastRow());
    assertNull(empty.rowsOp());
    assertEquals(5, styles.cellFormats());
    assertEquals(2, styles.cellFormatsAdded());
    assertEquals(4, stop.call());
    assertEquals(Integer.valueOf(7), stop.item());
  }
}
