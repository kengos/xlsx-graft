package io.github.kengos.xlsxgraft;

import java.time.Instant;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;

/**
 * The optional arguments of {@link Writer#create} and {@link Writer#createBytes}. A value of this
 * class does not change: each method returns a new one.
 *
 * <pre>{@code
 * WriteCreateOptions options =
 *     WriteCreateOptions.none()
 *         .defaultFont("Yu Gothic", 11)
 *         .created(Instant.now())
 *         .rules(VerifyRules.none().targets(Arrays.asList("excel >= 2016")));
 * }</pre>
 */
public final class WriteCreateOptions {

  private static final WriteCreateOptions NONE =
      new WriteCreateOptions(null, null, null, null, null);

  // The `default.font` of the create op, or null.
  final Map<String, Object> font;
  final Number rowHeight;
  final Instant created;
  final Instant modified;
  final VerifyRules rules;

  private WriteCreateOptions(
      Map<String, Object> font,
      Number rowHeight,
      Instant created,
      Instant modified,
      VerifyRules rules) {
    this.font = font;
    this.rowHeight = rowHeight;
    this.created = created;
    this.modified = modified;
    this.rules = rules;
  }

  /**
   * The options with nothing given.
   *
   * @return options that pass nothing to the engine
   */
  public static WriteCreateOptions none() {
    return NONE;
  }

  /**
   * These options with the font of the new workbook, sent as {@code default.font} of the {@code
   * create} op: a diagnostic about it points to {@code /default/font/name} or {@code
   * /default/font/size}.
   *
   * @param name the font's name
   * @param size the font's size in points: a Byte, Short, Integer, Long, Float or Double
   * @return the new options
   * @throws NullPointerException {@code name} or {@code size} is null
   * @throws IllegalArgumentException {@code size} is NaN, infinite or of another number type
   */
  public WriteCreateOptions defaultFont(String name, Number size) {
    Objects.requireNonNull(name, "name");
    Objects.requireNonNull(size, "size");
    Map<String, Object> given = new LinkedHashMap<>();
    given.put("name", name);
    given.put("size", NumberArgument.checked(size, Place.of("size")));
    return new WriteCreateOptions(
        Collections.unmodifiableMap(given), rowHeight, created, modified, rules);
  }

  /**
   * These options with the row height of the new workbook, sent as {@code default.rowHeight} of the
   * {@code create} op: a diagnostic about it points to {@code /default/rowHeight}.
   *
   * @param height the height in points: a Byte, Short, Integer, Long, Float or Double; null to give
   *     none
   * @return the new options
   * @throws IllegalArgumentException {@code height} is NaN, infinite or of another number type
   */
  public WriteCreateOptions defaultRowHeight(Number height) {
    Number checked = height == null ? null : NumberArgument.checked(height, Place.of("height"));
    return new WriteCreateOptions(font, checked, created, modified, rules);
  }

  /**
   * These options with the workbook's created date, written in UTC to the second (a fraction of a
   * second is cut off).
   *
   * @param at the date; null to give none
   * @return the new options
   * @throws IllegalArgumentException the year of {@code at} cannot be written with four digits
   */
  public WriteCreateOptions created(Instant at) {
    return new WriteCreateOptions(font, rowHeight, date(at), modified, rules);
  }

  /**
   * These options with the workbook's modified date, written as {@link #created(Instant)} writes
   * its date.
   *
   * @param at the date; null to give none
   * @return the new options
   * @throws IllegalArgumentException the year of {@code at} cannot be written with four digits
   */
  public WriteCreateOptions modified(Instant at) {
    return new WriteCreateOptions(font, rowHeight, created, date(at), rules);
  }

  /**
   * These options with the rules of the session, which replace the rules given before.
   *
   * @param rules the rules; null to give none
   * @return the new options
   */
  public WriteCreateOptions rules(VerifyRules rules) {
    return new WriteCreateOptions(font, rowHeight, created, modified, rules);
  }

  private static Instant date(Instant at) {
    return at == null ? null : WriteDates.checked(at, "at");
  }
}
