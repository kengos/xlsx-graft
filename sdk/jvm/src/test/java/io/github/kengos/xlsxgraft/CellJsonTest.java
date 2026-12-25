package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.OffsetDateTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;

class CellJsonTest {

  @Test
  void nullStringsBooleansAndNumbersAreSentAsTheyAre() {
    assertEquals("null", written(null));
    assertEquals("\"売上\"", written("売上"));
    assertEquals("\"\"", written(""));
    assertEquals("true", written(true));
    assertEquals("-1", written((byte) -1));
    assertEquals("2", written((short) 2));
    assertEquals("3", written(3));
    assertEquals("-9223372036854775808", written(Long.MIN_VALUE));
    assertEquals("0.1", written(0.1f));
    assertEquals("1.5", written(1.5d));
  }

  @Test
  void aDateATimeAndADateTimeAreSentAsTaggedCells() {
    assertEquals("{\"date\":\"0005-01-02\"}", written(LocalDate.of(5, 1, 2)));
    assertEquals("{\"date\":\"+10000-01-02\"}", written(LocalDate.of(10000, 1, 2)));
    assertEquals("{\"time\":\"09:05:07.250\"}", written(LocalTime.of(9, 5, 7, 250_999_999)));
    assertEquals("{\"time\":\"00:00:00.000\"}", written(LocalTime.MIDNIGHT));
    assertEquals(
        "{\"datetime\":\"0005-01-02T09:05:07.250\"}",
        written(LocalDateTime.of(5, 1, 2, 9, 5, 7, 250_999_999)));
  }

  @Test
  void theWallClockTimeOfADateTimeWithAnOffsetOrAZoneIsSentNotTheTimeInUtc() {
    assertEquals(
        "{\"datetime\":\"2026-12-15T00:30:00.000\"}",
        written(OffsetDateTime.of(2026, 12, 15, 0, 30, 0, 0, ZoneOffset.ofHours(5))));
    assertEquals(
        "{\"datetime\":\"2026-12-15T00:30:00.000\"}",
        written(ZonedDateTime.of(2026, 12, 15, 0, 30, 0, 0, ZoneId.of("Asia/Tokyo"))));
  }

  @Test
  void aDurationIsSentAsHoursMinutesAndSecondsTruncatedTowardZeroToMilliseconds() {
    assertEquals(duration("36:15:00.000"), written(Duration.ofHours(36).plusMinutes(15)));
    assertEquals(duration("-0:00:01.500"), written(Duration.ofMillis(-1500)));
    assertEquals(duration("-0:00:00.001"), written(Duration.ofNanos(-1_999_999)));
    assertEquals(duration("0:00:00.000"), written(Duration.ofNanos(-999_999)));
    assertEquals(duration("0:00:00.000"), written(Duration.ZERO));
    assertEquals(duration("-2562047788015215:30:08.000"), written(seconds(Long.MIN_VALUE, 0)));
    assertEquals(
        duration("2562047788015215:30:07.999"), written(seconds(Long.MAX_VALUE, 999_999_999)));
  }

  @Test
  void anErrorValueIsSentAsATaggedCell() {
    assertEquals("{\"error\":\"#N/A\"}", written(new CellError("#N/A")));
  }

  @Test
  void theDefaultLocaleChangesNoText() {
    Locale previous = Locale.getDefault();
    Locale.setDefault(Locale.forLanguageTag("ar-EG-u-nu-arab"));
    try {
      assertEquals("{\"date\":\"2026-12-15\"}", written(LocalDate.of(2026, 12, 15)));
      assertEquals(
          "{\"datetime\":\"2026-12-15T09:05:07.250\"}",
          written(LocalDateTime.of(2026, 12, 15, 9, 5, 7, 250_000_000)));
      assertEquals(duration("36:05:07.008"), written(Duration.ofMillis(129_907_008)));
      assertEquals("1.5", written(1.5));
    } finally {
      Locale.setDefault(previous);
    }
  }

  @Test
  void aMapIsATaggedCellSentWithItsKeysInCamelCase() {
    Map<String, Object> cell = map("formula", "A1", "some_key", Arrays.asList(map("a_b", 1)));

    assertEquals("{\"formula\":\"A1\",\"someKey\":[{\"aB\":1}]}", written(cell));
  }

  @Test
  void theNumberAndTheNumberResultOfATaggedCellAreSentAsTheyAre() {
    assertEquals("{\"number\":1.5}", written(map("number", 1.5)));
    assertEquals("{\"formula\":\"A1\",\"result\":2}", written(map("formula", "A1", "result", 2)));
  }

  @Test
  void aNumberOfATaggedCellIsRefusedAsTheNumberOfACellIs() {
    assertEquals(
        "`value.number` is a java.math.BigDecimal; give value.number.doubleValue(), which rounds a"
            + " number of more than 15 digits, or, as the whole cell,"
            + " Cell.string(value.number.toPlainString()), which"
            + " keeps every digit as text",
        refused(map("number", BigDecimal.ONE)));
    assertEquals("`value.number` is NaN or infinite", refused(map("number", Double.NaN)));
  }

  @Test
  void aDateATimeADurationOrAnErrorValueInsideATaggedCellIsNotConverted() {
    String dateTime = "Cell.datetime(\"2026-12-15T09:05:07.250\")";

    assertEquals(
        notConverted("date", "java.time.LocalDate", "Cell.date(\"2026-12-15\")"),
        refused(map("date", LocalDate.of(2026, 12, 15))));
    assertEquals(
        notConverted("time", "java.time.LocalTime", "Cell.time(\"09:05:07.250\")"),
        refused(map("time", LocalTime.NOON)));
    assertEquals(
        notConverted("duration", "java.time.Duration", "Cell.duration(\"36:15:00.000\")"),
        refused(map("duration", Duration.ZERO)));
    assertEquals(
        notConverted("error", "io.github.kengos.xlsxgraft.CellError", "Cell.error(\"#N/A\")"),
        refused(map("error", new CellError("#N/A"))));
    assertEquals(
        notConverted("datetime", "java.time.LocalDateTime", dateTime),
        refused(map("datetime", LocalDateTime.of(2026, 12, 15, 0, 0))));
    assertEquals(
        notConverted("datetime", "java.time.OffsetDateTime", dateTime),
        refused(map("datetime", OffsetDateTime.of(2026, 12, 15, 0, 0, 0, 0, ZoneOffset.UTC))));
    assertEquals(
        notConverted("datetime", "java.time.ZonedDateTime", dateTime),
        refused(
            map("datetime", ZonedDateTime.of(2026, 12, 15, 0, 0, 0, 0, ZoneId.of("Asia/Tokyo")))));
  }

  @Test
  void anInstantOrADateOfJavaUtilInsideATaggedCellIsRefusedSayingToWriteTheText() {
    String write =
        "; a date, a time, a Duration and a CellError are not converted inside a map; write the"
            + " text in a tagged cell, such as Cell.datetime(\"2026-12-15T09:05:07.250\")";

    assertEquals(
        "`value.date` is a java.time.Instant" + write, refused(map("date", Instant.EPOCH)));
    assertEquals(
        "`value.datetime` is a java.util.Date" + write,
        refused(map("datetime", new java.util.Date(0L))));
    assertEquals(
        "`value.datetime` is a java.sql.Timestamp" + write,
        refused(map("datetime", new java.sql.Timestamp(0L))));
  }

  @Test
  void aDateOrATimeOfJavaSqlInsideATaggedCellIsRefusedWithTheExampleOfItsKind() {
    String write =
        "; a date, a time, a Duration and a CellError are not converted inside a map; write the"
            + " text in a tagged cell, such as ";

    assertEquals(
        "`value.date` is a java.sql.Date" + write + "Cell.date(\"2026-12-15\")",
        refused(map("date", java.sql.Date.valueOf("2026-12-15"))));
    assertEquals(
        "`value.time` is a java.sql.Time" + write + "Cell.time(\"09:05:07.250\")",
        refused(map("time", java.sql.Time.valueOf("09:05:07"))));
  }

  @Test
  void theResultOfAFormulaThatIsACharacterOrAnEnumIsRefusedAsTheResultOfCellFormulaIs() {
    String taken =
        "; the result of a formula is null, a String, a Boolean, a Byte, Short, Integer, Long,"
            + " Float or Double";

    assertEquals(
        "`value.result` is a java.lang.Character" + taken,
        refused(map("formula", "A1", "result", 'c')));
    assertEquals(
        "`value.result` is a java.time.DayOfWeek" + taken,
        refused(map("formula", "A1", "result", java.time.DayOfWeek.MONDAY)));
  }

  @Test
  void aMapOrAListAsTheResultOfAFormulaIsSentForTheEngineToRefuse() {
    assertEquals("{\"result\":{\"aB\":null}}", written(map("result", map("a_b", null))));
    assertEquals(
        "{\"result\":[1,\"a\",true]}", written(map("result", Arrays.asList(1, "a", true))));
    assertEquals("{\"result\":null}", written(map("result", null)));
    assertEquals("{\"result\":\"a\"}", written(map("result", "a")));
    assertEquals("{\"result\":false}", written(map("result", false)));
  }

  @Test
  void theResultOfAFormulaInATaggedCellIsRefusedAsTheResultOfCellFormulaIs() {
    String taken =
        "; the result of a formula is null, a String, a Boolean, a Byte, Short, Integer, Long,"
            + " Float or Double";

    assertEquals(
        "`value.result` is a java.math.BigDecimal; give a Byte, Short, Integer, Long, Float or"
            + " Double, such as value.result.doubleValue()",
        refused(map("formula", "A1", "result", BigDecimal.ONE)));
    assertEquals(
        "`value.result` is a java.math.BigInteger; give a Byte, Short, Integer, Long, Float or"
            + " Double, such as value.result.longValueExact()",
        refused(map("formula", "A1", "result", BigInteger.ONE)));
    assertEquals(
        "`value.result` is a java.time.LocalDate" + taken,
        refused(map("formula", "A1", "result", LocalDate.of(2026, 12, 15))));
    assertEquals(
        "`value.result` is a java.time.Instant" + taken,
        refused(map("formula", "A1", "result", Instant.EPOCH)));
  }

  @Test
  void aNumberOfAnotherTypeNaNAndAnInfinityAreRefused() {
    assertEquals(
        "`value` is a java.math.BigDecimal; give value.doubleValue(), which rounds a number of more"
            + " than 15 digits, or, as the whole cell, Cell.string(value.toPlainString()), which keeps"
            + " every digit as"
            + " text",
        refused(new BigDecimal("1.5")));
    assertEquals(
        "`value` is a java.math.BigInteger; give value.longValueExact(), which the engine takes up"
            + " to 2^53, or, as the whole cell, Cell.string(value.toString()), which keeps every digit"
            + " as text",
        refused(BigInteger.ONE));
    assertEquals(
        "`value` is a java.util.concurrent.atomic.AtomicInteger; give a Byte, Short, Integer, Long,"
            + " Float or Double, such as value.doubleValue()",
        refused(new AtomicInteger()));
    for (Number number :
        new Number[] {
          Double.NaN,
          Double.POSITIVE_INFINITY,
          Double.NEGATIVE_INFINITY,
          Float.NaN,
          Float.POSITIVE_INFINITY,
          Float.NEGATIVE_INFINITY
        }) {
      assertEquals("`value` is NaN or infinite", refused(number));
    }
  }

  @Test
  void aValueOfATypeACellDoesNotHoldIsRefusedWithTheMessageOfCellRefusal() {
    assertEquals(
        "`value` is a java.lang.Character; a cell is null, a String, a Boolean, a Byte, Short,"
            + " Integer, Long, Float or Double, a LocalDate, LocalTime, LocalDateTime,"
            + " OffsetDateTime, ZonedDateTime or Duration, a CellError or a Map (a tagged cell, as"
            + " Cell.date and the like return); give value.toString()",
        refused(Character.valueOf('c')));
  }

  private static String notConverted(String key, String type, String example) {
    return "`value."
        + key
        + "` is a "
        + type
        + "; a date, a time, a Duration and a CellError are not converted inside a map; give value."
        + key
        + " as the cell's value itself, or write the text in a tagged cell, such as "
        + example;
  }

  private static Duration seconds(long seconds, long nanos) {
    return Duration.ofSeconds(seconds, nanos);
  }

  private static String duration(String text) {
    return "{\"duration\":\"" + text + "\"}";
  }

  private static Map<String, Object> map(Object... pairs) {
    Map<String, Object> map = new LinkedHashMap<>();
    for (int at = 0; at < pairs.length; at += 2) {
      map.put((String) pairs[at], pairs[at + 1]);
    }
    return map;
  }

  private static String written(Object value) {
    return JsonWriter.write(CellJson.of(value, Place.of("value")));
  }

  private static String refused(Object value) {
    return assertThrows(IllegalArgumentException.class, () -> written(value)).getMessage();
  }
}
