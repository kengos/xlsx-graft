package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.time.Duration;
import java.time.LocalDate;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;

class TaggedCellTest {

  @Test
  void aValueThatIsNeitherAMapNorSentWithATagIsUnderTheKeyValue() {
    assertEquals("{\"value\":5}", written(5, null));
    assertEquals("{\"value\":null}", written(null, null));
    assertEquals("{\"value\":\"a\",\"style\":\"S\"}", written("a", "S"));
    assertEquals("{\"value\":true,\"style\":\"\"}", written(true, ""));
  }

  @Test
  void theTagOfADateADurationOrAnErrorValueIsAMember() {
    assertEquals("{\"date\":\"2026-12-15\"}", written(LocalDate.of(2026, 12, 15), null));
    assertEquals("{\"duration\":\"0:00:01.000\",\"style\":\"S\"}", written(second(), "S"));
    assertEquals("{\"error\":\"#N/A\",\"style\":\"S\"}", written(new CellError("#N/A"), "S"));
  }

  @Test
  void theMembersOfAMapAreSentWithTheStyleGiven() {
    Map<String, Object> cell = new LinkedHashMap<>();
    cell.put("formula", "A1");
    cell.put("some_key", 1);

    assertEquals("{\"formula\":\"A1\",\"someKey\":1}", written(cell, null));
    assertEquals("{\"formula\":\"A1\",\"someKey\":1,\"style\":\"S\"}", written(cell, "S"));
    assertEquals("{\"style\":\"A\"}", written(Collections.singletonMap("style", "A"), null));
    assertEquals("{formula=A1, some_key=1}", cell.toString());
  }

  @Test
  void theStyleGivenIsNotPutIntoTheMapOfTheCaller() {
    Map<String, Object> cell = new LinkedHashMap<>();
    cell.put("formula", "A1");

    assertEquals("{\"formula\":\"A1\",\"style\":\"S\"}", written(cell, "S"));
    assertEquals("{formula=A1}", cell.toString());
  }

  @Test
  void aStyleGivenTwiceIsRefusedAlsoWhenTheStyleOfTheMapIsNull() {
    for (Object style : new Object[] {"A", null}) {
      IllegalArgumentException error =
          assertThrows(
              IllegalArgumentException.class,
              () -> written(Collections.singletonMap("style", style), "B"));

      assertEquals(
          "`value` is a Map with the key style and the style argument is given too; give only one"
              + " of them",
          error.getMessage());
    }
  }

  private static Duration second() {
    return Duration.ofSeconds(1);
  }

  private static String written(Object value, String style) {
    return JsonWriter.write(TaggedCell.members(value, style, Place.of("value")));
  }
}
