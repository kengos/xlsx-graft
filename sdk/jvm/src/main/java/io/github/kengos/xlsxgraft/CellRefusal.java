// The messages for a cell's value of a type a cell does not hold, and for a date, a time, a
// Duration or a CellError inside a map, ending with how the caller can give the value.

package io.github.kengos.xlsxgraft;

import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalTime;

final class CellRefusal {

  private CellRefusal() {}

  /** The exception for {@code value}, a value of another type than a cell holds. */
  static IllegalArgumentException of(Object value, Place place) {
    return new IllegalArgumentException(
        place.subject()
            + " is a "
            + value.getClass().getTypeName()
            + "; a cell is null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double,"
            + " a LocalDate, LocalTime, LocalDateTime, OffsetDateTime, ZonedDateTime or Duration, a"
            + " CellError or a Map (a tagged cell, as Cell.date and the like return); "
            + hint(value, place.toString()));
  }

  /**
   * The exception for {@code value}, a date, a time, a Duration or a CellError inside a map. The
   * message for an Instant or a java.util.Date does not say to give the value as the cell's value:
   * a cell does not hold a value of those types.
   */
  static IllegalArgumentException insideMap(Object value, Place place) {
    boolean held = !(value instanceof Instant || value instanceof java.util.Date);
    return new IllegalArgumentException(
        place.subject()
            + " is a "
            + value.getClass().getTypeName()
            + "; a date, a time, a Duration and a CellError are not converted inside a map; "
            + (held ? "give " + place + " as the cell's value itself, or " : "")
            + "write the text in a tagged cell, such as "
            + example(value));
  }

  // The call of Cell that writes the text for a value of the type of `value`.
  private static String example(Object value) {
    if (value instanceof LocalDate) {
      return "Cell.date(\"2026-12-15\")";
    }
    if (value instanceof LocalTime) {
      return "Cell.time(\"09:05:07.250\")";
    }
    if (value instanceof Duration) {
      return "Cell.duration(\"36:15:00.000\")";
    }
    if (value instanceof CellError) {
      return "Cell.error(\"#N/A\")";
    }
    switch (sqlType(value)) {
      case "java.sql.Date":
        return "Cell.date(\"2026-12-15\")";
      case "java.sql.Time":
        return "Cell.time(\"09:05:07.250\")";
      default:
    }
    return "Cell.datetime(\"2026-12-15T09:05:07.250\")";
  }

  private static String hint(Object value, String path) {
    if (value instanceof Instant) {
      return wallClock(path);
    }
    if (value instanceof java.util.Date) {
      switch (sqlType(value)) {
        case "java.sql.Date":
          return "give " + path + ".toLocalDate()";
        case "java.sql.Time":
          return "give " + path + ".toLocalTime()";
        case "java.sql.Timestamp":
          return "give " + path + ".toLocalDateTime()";
        default:
      }
      return wallClock(path + ".toInstant()");
    }
    if (value instanceof Character) {
      return "give " + path + ".toString()";
    }
    if (value instanceof Enum) {
      return "give " + path + ".name() or another String";
    }
    return "convert " + path + " to one of these, such as a String";
  }

  // The name of the class of java.sql that `value` is of, itself or as a subclass; "" for another
  // value. The classes are identified by their names, so that a runtime without the java.sql module
  // can load CellRefusal.
  private static String sqlType(Object value) {
    for (Class<?> type = value.getClass(); type != null; type = type.getSuperclass()) {
      String name = type.getName();
      if (name.equals("java.sql.Date")
          || name.equals("java.sql.Time")
          || name.equals("java.sql.Timestamp")) {
        return name;
      }
    }
    return "";
  }

  private static String wallClock(String instant) {
    return "a cell holds no time zone, so give the wall-clock time, LocalDateTime.ofInstant("
        + instant
        + ", zone)";
  }
}
