// CellOp: the members of the cell op for a value, a style and replaceFormat.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import org.junit.jupiter.api.Test;

class CellOpTest {

  @Test
  void theMembersAreTheOpTheSheetTheCellTheTaggedCellAndReplaceFormat() {
    assertEquals(
        map(
            "op", "cell",
            "sheet", "S",
            "at", "A1",
            "value", 1,
            "style", "Bold",
            "replaceFormat", true),
        CellOp.of("S", "A1", 1, "Bold", true).members());
  }

  @Test
  void aMapGivenAsTheValueWithTheKeySheetIsRefused() {
    IllegalArgumentException refused =
        assertThrows(
            IllegalArgumentException.class,
            () -> CellOp.of("Data", "A1", map("sheet", "T"), null, null));

    assertEquals(
        "`value` (cell A1 of the sheet Data) is a Map with the key sheet, which the cell op sets",
        refused.getMessage());
  }
}
