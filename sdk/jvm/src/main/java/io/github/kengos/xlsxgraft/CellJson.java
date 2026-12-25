// The value of a cell as it is sent: null, a String, a Boolean or a number as it is; a Map (a
// tagged cell) with its keys in camelCase; a date, a time, a Duration or a CellError as a tagged
// cell of one member ({"date":"2026-12-15"}). Whether a year, the hours of a duration or an integer
// past 2^53 is in range is checked by the engine, not by CellJson.

package io.github.kengos.xlsxgraft;

import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.OffsetDateTime;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

final class CellJson {

  private static final DateTimeFormatter TIME =
      DateTimeFormatter.ofPattern("HH:mm:ss.SSS", Locale.ROOT);

  private static final int NANOS_PER_SECOND = 1_000_000_000;

  private CellJson() {}

  /**
   * What is sent for the cell's value {@code value}.
   *
   * @throws IllegalArgumentException the value, or a value inside a map, cannot be sent
   */
  static Object of(Object value, Place place) {
    if (value == null || value instanceof String || value instanceof Boolean) {
      return value;
    }
    if (value instanceof Number) {
      return NumberArgument.cell((Number) value, place);
    }
    if (value instanceof Map) {
      return OpValues.members((Map<?, ?>) value, place, CellJson::member);
    }
    Map<String, Object> tagged = tag(value);
    if (tagged == null) {
      throw CellRefusal.of(value, place);
    }
    return tagged;
  }

  /**
   * {@code value} as {@code h:mm:ss.sss}, truncated toward zero to milliseconds, days counted as
   * hours. A duration that is still negative after the truncation starts with {@code -}. Every
   * Duration has a text: no step overflows.
   */
  static String durationText(Duration value) {
    long seconds = value.getSeconds();
    int nanos = value.getNano();
    // A negative Duration holds the second before it and positive nanoseconds. Both are made to
    // have the same sign, so that the divisions truncate toward zero.
    if (seconds < 0 && nanos > 0) {
      seconds++;
      nanos -= NANOS_PER_SECOND;
    }
    int millis = nanos / 1_000_000;
    return String.format(
        Locale.ROOT,
        "%s%d:%02d:%02d.%03d",
        seconds < 0 || millis < 0 ? "-" : "",
        Math.abs(seconds / 3600),
        Math.abs(seconds / 60 % 60),
        Math.abs(seconds % 60),
        Math.abs(millis));
  }

  // A member of a tagged cell, under the key `key`. A date, a time, a Duration and a CellError are
  // not converted inside a map. The engine takes no tagged cell, map or list as the result of a
  // formula. A map or a list under "result" is sent for the engine to refuse; a value of another
  // type under "result" is refused with the message of Cell.formula.
  private static Object member(String key, Object value, Place place) {
    boolean result = key.equals("result");
    if (value instanceof Number) {
      return result
          ? NumberArgument.checked((Number) value, place)
          : NumberArgument.cell((Number) value, place);
    }
    if (result) {
      if (!(value == null
          || value instanceof String
          || value instanceof Boolean
          || value instanceof Map
          || value instanceof List)) {
        throw CellArgument.refusedResult(value, place);
      }
    } else if (tag(value) != null || value instanceof Instant || value instanceof java.util.Date) {
      throw CellRefusal.insideMap(value, place);
    }
    return OpValues.value(value, place);
  }

  // The tagged cell for a date, a time, a Duration or a CellError; null for another value. The
  // date-time of an OffsetDateTime or a ZonedDateTime is its own wall-clock time.
  private static Map<String, Object> tag(Object value) {
    if (value instanceof LocalDate) {
      return tagged("date", value.toString());
    }
    if (value instanceof LocalTime) {
      return tagged("time", TIME.format((LocalTime) value));
    }
    if (value instanceof LocalDateTime) {
      return dateTime((LocalDateTime) value);
    }
    if (value instanceof OffsetDateTime) {
      return dateTime(((OffsetDateTime) value).toLocalDateTime());
    }
    if (value instanceof ZonedDateTime) {
      return dateTime(((ZonedDateTime) value).toLocalDateTime());
    }
    if (value instanceof Duration) {
      return tagged("duration", durationText((Duration) value));
    }
    if (value instanceof CellError) {
      return tagged("error", ((CellError) value).text());
    }
    return null;
  }

  private static Map<String, Object> dateTime(LocalDateTime value) {
    return tagged("datetime", value.toLocalDate() + "T" + TIME.format(value));
  }

  private static Map<String, Object> tagged(String tag, String text) {
    Map<String, Object> cell = new LinkedHashMap<>();
    cell.put(tag, text);
    return cell;
  }
}
