// OpMap: which members of an op are put, and in what order.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.ArrayList;
import java.util.Arrays;
import org.junit.jupiter.api.Test;

class OpMapTest {

  @Test
  void aNullRequiredValueIsPutAndANullOptionalValueIsNot() {
    OpMap op = OpMap.of("merge").required("sheet", null).optional("clearValues", null);

    assertEquals(map("op", "merge", "sheet", null), op.members());
  }

  @Test
  void theKeysStayInTheOrderFirstPutAndALaterValueReplacesAnEarlierOne() {
    OpMap op =
        OpMap.of("cell")
            .required("sheet", "S")
            .all(map("replaceFormat", true, "value", 1))
            .optional("replaceFormat", false);

    assertEquals(
        Arrays.asList("op", "sheet", "replaceFormat", "value"),
        new ArrayList<>(op.members().keySet()));
    assertEquals(map("op", "cell", "sheet", "S", "replaceFormat", false, "value", 1), op.members());
  }
}
