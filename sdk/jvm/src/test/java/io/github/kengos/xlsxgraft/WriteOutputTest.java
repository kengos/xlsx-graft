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
  void toStringShowsTheWorkbookAsItsLengthAndTheElementsOfTheLists() {
    WriteOutput output =
        new WriteOutput(
            new byte[] {1, 2},
            Arrays.asList(
                new WriteOutputSheet("A", true, 1, 3, "appendRows"),
                new WriteOutputSheet("B", false, null, null, null)),
            new WriteOutputStylesPart(5, 2),
            Arrays.asList(new Diagnostic("code", "warn", "message")),
            new WriteOutputStop(4, 7));

    assertEquals(
        "WriteOutput[workbook=<2 bytes>, sheets=[WriteOutputSheet[name=A, added=true, firstRow=1,"
            + " lastRow=3, rowsOp=appendRows], WriteOutputSheet[name=B, added=false,"
            + " firstRow=null, lastRow=null, rowsOp=null]],"
            + " stylesPart=WriteOutputStylesPart[cellFormats=5, cellFormatsAdded=2],"
            + " carriedDiagnostics=[code: message], stop=WriteOutputStop[call=4, item=7]]",
        output.toString());
  }

  @Test
  void toStringShowsNullForAMemberThatIsNull() {
    WriteOutput output =
        new WriteOutput(
            null,
            Collections.<WriteOutputSheet>emptyList(),
            null,
            Collections.<Diagnostic>emptyList(),
            null);

    assertEquals(
        "WriteOutput[workbook=null, sheets=[], stylesPart=null, carriedDiagnostics=[], stop=null]",
        output.toString());
    assertEquals("WriteOutputStop[call=0, item=null]", new WriteOutputStop(0, null).toString());
  }

  @Test
  void workbookReturnsTheArrayItWasGiven() {
    byte[] workbook = {1, 2};

    WriteOutput output =
        new WriteOutput(
            workbook,
            Collections.<WriteOutputSheet>emptyList(),
            null,
            Collections.<Diagnostic>emptyList(),
            null);

    assertSame(workbook, output.workbook());
    assertSame(workbook, output.workbook());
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
