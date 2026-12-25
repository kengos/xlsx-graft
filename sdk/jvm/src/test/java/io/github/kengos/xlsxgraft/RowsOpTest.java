// RowsOp: the members of a row op for the rows and the columns of a call.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import org.junit.jupiter.api.Test;

class RowsOpTest {

  @Test
  void theMembersAreTheOpTheSheetTheColumnsAndTheRowsInThatOrder() {
    OpMap op =
        RowsOp.of(
            "rows",
            "S",
            Collections.singletonList(new Object[] {1}),
            Arrays.asList(map("number_format", "0"), null));

    assertEquals(
        Arrays.asList("op", "sheet", "columns", "rows"), new ArrayList<>(op.members().keySet()));
    assertEquals(
        map(
            "op",
            "rows",
            "sheet",
            "S",
            "columns",
            Arrays.asList(map("numberFormat", "0"), null),
            "rows",
            Collections.singletonList(map("cells", Collections.singletonList(1)))),
        op.members());
  }

  @Test
  void nullColumnsAreNotPutAndNullRowsArePutAsNull() {
    assertEquals(
        map("op", "appendRows", "sheet", "S", "rows", null),
        RowsOp.of("appendRows", "S", null, null).members());
  }

  @Test
  void aValueOfAColumnThatCannotBeSentIsRefusedWithItsPosition() {
    IllegalArgumentException refused =
        assertThrows(
            IllegalArgumentException.class,
            () ->
                RowsOp.of(
                    "rows",
                    "S",
                    null,
                    Arrays.asList(map(), map("style", Collections.singleton("a")))));

    assertEquals(
        "`columns[1].style` (the sheet S) is a java.util.Collections$SingletonSet; a value of a map"
            + " is null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double, a Map"
            + " or a List",
        refused.getMessage());
  }
}
