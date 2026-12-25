package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigDecimal;
import java.time.Duration;
import java.time.LocalDate;
import java.util.Map;
import org.junit.jupiter.api.Test;

class CellTest {

  private static final String TAKEN =
      "null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double";

  @Test
  void aStringANumberAndABooleanCellHoldTheValueUnderTheirTag() {
    assertCell("{\"string\":\"007\"}", Cell.string("007"));
    assertCell("{\"string\":\"\",\"style\":\"S\"}", Cell.string("", "S"));
    assertCell("{\"string\":null}", Cell.string(null));
    assertCell("{\"number\":1.5}", Cell.number(1.5));
    assertCell("{\"number\":2,\"style\":\"S\"}", Cell.number(2L, "S"));
    assertCell("{\"number\":null}", Cell.number(null));
    assertCell("{\"bool\":true}", Cell.bool(true));
    assertCell("{\"bool\":false,\"style\":\"S\"}", Cell.bool(false, "S"));
  }

  @Test
  void aDateATimeADateTimeAndAnErrorValueCellHoldTheTextUnchanged() {
    assertCell("{\"date\":\"2026-12-15\"}", Cell.date("2026-12-15"));
    assertCell("{\"date\":\"x\",\"style\":\"S\"}", Cell.date("x", "S"));
    assertCell("{\"time\":\"09:05\"}", Cell.time("09:05"));
    assertCell("{\"time\":\"09:05\",\"style\":\"S\"}", Cell.time("09:05", "S"));
    assertCell("{\"datetime\":\"2026-12-15T09:05\"}", Cell.datetime("2026-12-15T09:05"));
    assertCell("{\"datetime\":null,\"style\":\"S\"}", Cell.datetime(null, "S"));
    assertCell("{\"error\":\"#N/A\"}", Cell.error("#N/A"));
    assertCell("{\"error\":\"#N/A\",\"style\":\"S\"}", Cell.error("#N/A", "S"));
  }

  @Test
  void aDurationCellHoldsTheTextOrTheTextOfADuration() {
    Duration duration = Duration.ofMinutes(2175);

    assertCell("{\"duration\":\"36:15\"}", Cell.duration("36:15"));
    assertCell("{\"duration\":\"36:15\",\"style\":\"S\"}", Cell.duration("36:15", "S"));
    assertCell("{\"duration\":\"36:15:00.000\"}", Cell.duration(duration));
    assertCell("{\"duration\":\"36:15:00.000\",\"style\":\"S\"}", Cell.duration(duration, "S"));
    assertCell("{\"duration\":null}", Cell.duration((Duration) null));
    assertCell("{\"duration\":null}", Cell.duration((String) null));
  }

  @Test
  void aValueCellHoldsTheValue() {
    assertCell("{\"value\":\"a\"}", Cell.value("a"));
    assertCell("{\"value\":null}", Cell.value(null));
    assertCell("{\"value\":true,\"style\":\"S\"}", Cell.value(true, "S"));
    assertCell("{\"value\":3,\"style\":\"\"}", Cell.value(3, ""));
  }

  @Test
  void aFormulaCellHasNoKeyForAResultAnArrayOrAStyleThatIsNull() {
    assertCell("{\"formula\":\"SUM(A1:A2)\"}", Cell.formula("SUM(A1:A2)"));
    assertCell("{\"formula\":\"x\"}", Cell.formula("x", null));
    assertCell("{\"formula\":\"x\"}", Cell.formula("x", null, null, null));
    assertCell("{\"formula\":null}", Cell.formula(null));
    assertCell("{\"formula\":\"x\",\"result\":false}", Cell.formula("x", false));
    assertCell(
        "{\"formula\":\"x\",\"result\":\"\",\"array\":\"\",\"style\":\"\"}",
        Cell.formula("x", "", "", ""));
    assertCell(
        "{\"formula\":\"x\",\"result\":1,\"array\":\"A1:A2\",\"style\":\"S\"}",
        Cell.formula("x", 1, "A1:A2", "S"));
    assertCell("{\"formula\":\"x\",\"style\":\"S\"}", Cell.formula("x", null, null, "S"));
  }

  @Test
  void aValueOfAnotherTypeIsRefused() {
    assertEquals(
        "`value` is a java.time.LocalDate; Cell.value takes "
            + TAKEN
            + "; give a LocalDate, LocalTime, LocalDateTime or Duration to the op method itself, or"
            + " use Cell.date and the like",
        refused(() -> Cell.value(LocalDate.of(2026, 12, 15))));
    assertEquals(
        "`value` is a java.math.BigDecimal; give value.doubleValue(), which rounds a number of more"
            + " than 15 digits, or, as the whole cell, Cell.string(value.toPlainString()), which keeps"
            + " every digit as"
            + " text",
        refused(() -> Cell.value(BigDecimal.ONE, "S")));
    assertEquals(
        "`value` is a java.math.BigDecimal; give value.doubleValue(), which rounds a number of more"
            + " than 15 digits, or, as the whole cell, Cell.string(value.toPlainString()), which keeps"
            + " every digit as"
            + " text",
        refused(() -> Cell.number(BigDecimal.ONE)));
    assertEquals("`value` is NaN or infinite", refused(() -> Cell.number(Double.NaN, "S")));
  }

  @Test
  void aResultOfAnotherTypeIsRefused() {
    assertEquals(
        "`result` is a java.time.LocalDate; the result of a formula is " + TAKEN,
        refused(() -> Cell.formula("x", LocalDate.of(2026, 12, 15))));
    assertEquals(
        "`result` is a java.util.LinkedHashMap; the result of a formula is " + TAKEN,
        refused(() -> Cell.formula("x", new java.util.LinkedHashMap<>(), "A1", "S")));
    assertEquals(
        "`result` is a java.math.BigDecimal; give a Byte, Short, Integer, Long, Float or Double,"
            + " such as result.doubleValue()",
        refused(() -> Cell.formula("x", BigDecimal.ONE)));
    for (Number result :
        new Number[] {Double.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY}) {
      assertEquals("`result` is NaN or infinite", refused(() -> Cell.formula("x", result)));
    }
  }

  // The whole map, its keys in the order given by the JSON text, and no change allowed.
  private static void assertCell(String json, Map<String, Object> cell) {
    assertEquals(json, JsonWriter.write(cell));
    assertThrows(UnsupportedOperationException.class, () -> cell.put("style", "T"));
    assertThrows(UnsupportedOperationException.class, () -> cell.clear());
  }

  private static String refused(org.junit.jupiter.api.function.Executable call) {
    return assertThrows(IllegalArgumentException.class, call).getMessage();
  }
}
