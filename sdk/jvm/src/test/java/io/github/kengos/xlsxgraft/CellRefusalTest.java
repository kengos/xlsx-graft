package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.DayOfWeek;
import java.time.Instant;
import java.util.ArrayList;
import org.junit.jupiter.api.Test;

class CellRefusalTest {

  private static final String TAKEN =
      "; a cell is null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double, a"
          + " LocalDate, LocalTime, LocalDateTime, OffsetDateTime, ZonedDateTime or Duration, a"
          + " CellError or a Map (a tagged cell, as Cell.date and the like return); ";

  private enum Unit {
    ONE,
    TWO {
      @Override
      public String toString() {
        return "two";
      }
    }
  }

  private static final class Money {}

  @Test
  void anInstantIsRefusedSayingHowToGiveTheWallClockTime() {
    assertEquals(
        "`value` is a java.time.Instant"
            + TAKEN
            + "a cell holds no time zone, so give the wall-clock time,"
            + " LocalDateTime.ofInstant(value, zone)",
        refused(Instant.EPOCH));
  }

  @Test
  void theDateTypesOfJavaSqlAreRefusedSayingHowToConvertThem() {
    assertEquals(
        "`value` is a java.sql.Date" + TAKEN + "give value.toLocalDate()",
        refused(java.sql.Date.valueOf("2026-12-15")));
    assertEquals(
        "`value` is a java.sql.Time" + TAKEN + "give value.toLocalTime()",
        refused(java.sql.Time.valueOf("09:05:07")));
    assertEquals(
        "`value` is a java.sql.Timestamp" + TAKEN + "give value.toLocalDateTime()",
        refused(java.sql.Timestamp.valueOf("2026-12-15 09:05:07")));
  }

  @Test
  void aSubclassOfADateTypeOfJavaSqlIsRefusedAsItsSuperclassIs() {
    java.sql.Timestamp value = new java.sql.Timestamp(0L) {};

    assertEquals(
        "`value` is a io.github.kengos.xlsxgraft.CellRefusalTest$1"
            + TAKEN
            + "give value.toLocalDateTime()",
        refused(value));
  }

  @Test
  void anotherDateOfJavaUtilIsRefusedSayingHowToGiveTheWallClockTime() {
    assertEquals(
        "`value` is a java.util.Date"
            + TAKEN
            + "a cell holds no time zone, so give the wall-clock time,"
            + " LocalDateTime.ofInstant(value.toInstant(), zone)",
        refused(new java.util.Date(0L)));
  }

  @Test
  void aCharacterAndAnEnumAreRefusedSayingHowToGiveAString() {
    assertEquals(
        "`value` is a java.lang.Character" + TAKEN + "give value.toString()", refused('c'));
    assertEquals(
        "`value` is a java.time.DayOfWeek" + TAKEN + "give value.name() or another String",
        refused(DayOfWeek.MONDAY));
    assertEquals(
        "`value` is a io.github.kengos.xlsxgraft.CellRefusalTest$Unit"
            + TAKEN
            + "give value.name() or another String",
        refused(Unit.ONE));
    assertEquals(
        "`value` is a io.github.kengos.xlsxgraft.CellRefusalTest$Unit$1"
            + TAKEN
            + "give value.name() or another String",
        refused(Unit.TWO));
  }

  @Test
  void aValueOfAnotherTypeIsRefusedNamingTheTypesACellHolds() {
    assertEquals(
        "`value` is a java.util.ArrayList"
            + TAKEN
            + "convert value to one of these, such as a String",
        refused(new ArrayList<>()));
    assertEquals(
        "`value` is a java.lang.Object[]"
            + TAKEN
            + "convert value to one of these, such as a String",
        refused(new Object[0]));
    assertEquals(
        "`value` is a io.github.kengos.xlsxgraft.CellRefusalTest$Money"
            + TAKEN
            + "convert value to one of these, such as a String",
        refused(new Money()));
  }

  @Test
  void theContextOfThePlaceIsWrittenOnce() {
    assertEquals(
        "`value` (cell A1 of the sheet Data) is a java.lang.Character"
            + TAKEN
            + "give value.toString()",
        CellRefusal.of('c', Place.of("value", "cell A1 of the sheet Data")).getMessage());
  }

  private static String refused(Object value) {
    return CellRefusal.of(value, Place.of("value")).getMessage();
  }
}
