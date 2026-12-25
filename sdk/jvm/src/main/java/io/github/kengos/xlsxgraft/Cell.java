// Builds tagged cells, the Maps that say the type, style or formula of a cell's value. Only a
// Duration is converted. Cell checks the type of a number, a value and a result; the engine checks
// the text and the range under a tag.

package io.github.kengos.xlsxgraft;

import java.time.Duration;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Tagged cells: a cell value that says its type, such as {@code {"date":"2026-12-15"}}. Each method
 * returns a new map that cannot be changed.
 *
 * <p>{@link XlsxReader} reads a date, a time, a date-time or a duration as a {@code Double} when
 * the cell's number format is not one of a date, a time or a duration. To read the value back as
 * its type, name a style whose {@code numberFormat} is of that kind: {@code Cell.date("2026-12-15",
 * "Day")} with the format {@code yyyy/mm/dd} ({@code date.toString()} gives the text of a {@code
 * LocalDate}), or a column {@code {"type":"date","style":"Day"}} of a rows op.
 *
 * <p>To give a date a style, the methods of this class are not needed: pass the date itself to a
 * method of {@link WriteSession} with the name of the style, such as {@code session.cell("Data",
 * "B2", date, "Day")}.
 */
public final class Cell {

  private Cell() {}

  /**
   * A string.
   *
   * @param value the text
   * @return the tagged cell
   */
  public static Map<String, Object> string(String value) {
    return string(value, null);
  }

  /**
   * A string with a style.
   *
   * @param value the text
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   */
  public static Map<String, Object> string(String value, String style) {
    return tagged("string", value, style);
  }

  /**
   * A number.
   *
   * @param value the number: a Byte, Short, Integer, Long, Float or Double
   * @return the tagged cell
   * @throws IllegalArgumentException {@code value} is NaN, infinite or of another number type
   */
  public static Map<String, Object> number(Number value) {
    return number(value, null);
  }

  /**
   * A number with a style.
   *
   * @param value the number: a Byte, Short, Integer, Long, Float or Double
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   * @throws IllegalArgumentException {@code value} is NaN, infinite or of another number type
   */
  public static Map<String, Object> number(Number value, String style) {
    Number checked = value == null ? null : NumberArgument.cell(value, Place.of("value"));
    return tagged("number", checked, style);
  }

  /**
   * A boolean.
   *
   * @param value the boolean
   * @return the tagged cell
   */
  public static Map<String, Object> bool(boolean value) {
    return bool(value, null);
  }

  /**
   * A boolean with a style.
   *
   * @param value the boolean
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   */
  public static Map<String, Object> bool(boolean value, String style) {
    return tagged("bool", value, style);
  }

  /**
   * A date.
   *
   * @param value the date as {@code YYYY-MM-DD}
   * @return the tagged cell
   */
  public static Map<String, Object> date(String value) {
    return date(value, null);
  }

  /**
   * A date with a style.
   *
   * @param value the date as {@code YYYY-MM-DD}
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   */
  public static Map<String, Object> date(String value, String style) {
    return tagged("date", value, style);
  }

  /**
   * A time of day.
   *
   * @param value the time as {@code hh:mm:ss.sss}
   * @return the tagged cell
   */
  public static Map<String, Object> time(String value) {
    return time(value, null);
  }

  /**
   * A time of day with a style.
   *
   * @param value the time as {@code hh:mm:ss.sss}
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   */
  public static Map<String, Object> time(String value, String style) {
    return tagged("time", value, style);
  }

  /**
   * A date and time.
   *
   * @param value the date and time as {@code YYYY-MM-DDThh:mm:ss.sss}
   * @return the tagged cell
   */
  public static Map<String, Object> datetime(String value) {
    return datetime(value, null);
  }

  /**
   * A date and time with a style.
   *
   * @param value the date and time as {@code YYYY-MM-DDThh:mm:ss.sss}
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   */
  public static Map<String, Object> datetime(String value, String style) {
    return tagged("datetime", value, style);
  }

  /**
   * An elapsed time.
   *
   * @param value the elapsed time as {@code h:mm:ss.sss}
   * @return the tagged cell
   */
  public static Map<String, Object> duration(String value) {
    return duration(value, null);
  }

  /**
   * An elapsed time with a style.
   *
   * @param value the elapsed time as {@code h:mm:ss.sss}
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   */
  public static Map<String, Object> duration(String value, String style) {
    return tagged("duration", value, style);
  }

  /**
   * An elapsed time.
   *
   * @param value the elapsed time, truncated toward zero to milliseconds
   * @return the tagged cell
   */
  public static Map<String, Object> duration(Duration value) {
    return duration(value, null);
  }

  /**
   * An elapsed time with a style.
   *
   * @param value the elapsed time, truncated toward zero to milliseconds
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   */
  public static Map<String, Object> duration(Duration value, String style) {
    return tagged("duration", value == null ? null : CellJson.durationText(value), style);
  }

  /**
   * An error value.
   *
   * @param value the error as the workbook writes it, such as {@code #N/A}
   * @return the tagged cell
   */
  public static Map<String, Object> error(String value) {
    return error(value, null);
  }

  /**
   * An error value with a style.
   *
   * @param value the error as the workbook writes it, such as {@code #N/A}
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   */
  public static Map<String, Object> error(String value, String style) {
    return tagged("error", value, style);
  }

  /**
   * A value read by the type of its column.
   *
   * @param value null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double
   * @return the tagged cell
   * @throws IllegalArgumentException {@code value} is of another type, NaN or infinite
   */
  public static Map<String, Object> value(Object value) {
    return value(value, null);
  }

  /**
   * A value read by the type of its column, with a style.
   *
   * @param value null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   * @throws IllegalArgumentException {@code value} is of another type, NaN or infinite
   */
  public static Map<String, Object> value(Object value, String style) {
    return tagged("value", CellArgument.value(value), style);
  }

  /**
   * A formula.
   *
   * @param text the formula, without the {@code =}
   * @return the tagged cell
   */
  public static Map<String, Object> formula(String text) {
    return formula(text, null);
  }

  /**
   * A formula with its result. The second argument is the result, not a style.
   *
   * @param text the formula, without the {@code =}
   * @param result the value the formula was last calculated to: null to give none, a String, a
   *     Boolean, a Byte, Short, Integer, Long, Float or Double
   * @return the tagged cell
   * @throws IllegalArgumentException {@code result} is of another type, NaN or infinite
   */
  public static Map<String, Object> formula(String text, Object result) {
    return formula(text, result, null, null);
  }

  /**
   * A formula with its result, the range of an array formula and a style.
   *
   * @param text the formula, without the {@code =}
   * @param result as for {@link #formula(String, Object)}
   * @param array the range of an array formula; null to give none
   * @param style the name of the cell's style; null to give none
   * @return the tagged cell
   * @throws IllegalArgumentException {@code result} is of another type, NaN or infinite
   */
  public static Map<String, Object> formula(
      String text, Object result, String array, String style) {
    Map<String, Object> cell = new LinkedHashMap<>();
    cell.put("formula", text);
    if (result != null) {
      cell.put("result", CellArgument.result(result));
    }
    if (array != null) {
      cell.put("array", array);
    }
    return styled(cell, style);
  }

  private static Map<String, Object> tagged(String tag, Object value, String style) {
    Map<String, Object> cell = new LinkedHashMap<>();
    cell.put(tag, value);
    return styled(cell, style);
  }

  private static Map<String, Object> styled(Map<String, Object> cell, String style) {
    if (style != null) {
      cell.put("style", style);
    }
    return Collections.unmodifiableMap(cell);
  }
}
