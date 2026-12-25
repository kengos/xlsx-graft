package io.github.kengos.xlsxgraft;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * The format of a style, which {@link WriteSession#style} declares under a name. A value of this
 * class does not change: each method returns a new one. A null argument leaves the method's key out
 * of the op, also when an earlier call of the same method gave a value; an argument that is not
 * null replaces the earlier value.
 *
 * <p>The keys of a map, at any depth, may be snake_case or camelCase and are sent in camelCase. A
 * value inside a map is null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double, a
 * Map or a List. The map is copied when the method is called, so changing the map afterwards does
 * not change the format. The SDK does not check which keys and values the map of each method may
 * hold: the engine ends the session at the {@code style} op when a map holds a key or a value the
 * engine does not take.
 *
 * <pre>{@code
 * StyleFormat head =
 *     StyleFormat.none()
 *         .font(Collections.singletonMap("bold", true))
 *         .numberFormat("yyyy/mm/dd");
 * session.style("Head", head);
 * }</pre>
 */
public final class StyleFormat {

  private static final StyleFormat NONE = new StyleFormat(Collections.<String, Object>emptyMap());

  // The keys of the style op that were given, in the order given.
  final Map<String, Object> members;

  private StyleFormat(Map<String, Object> members) {
    this.members = members;
  }

  /**
   * The format with nothing given.
   *
   * @return a format that changes nothing of a cell's format
   */
  public static StyleFormat none() {
    return NONE;
  }

  /**
   * This format with a font.
   *
   * @param font the keys {@code name}, {@code size}, {@code bold}, {@code italic}, {@code strike},
   *     {@code underline}, {@code color} and {@code verticalAlign}; null to leave the key out
   * @return the new format
   * @throws IllegalArgumentException the map holds a value of a type the description of this class
   *     does not list, NaN or an infinity
   */
  public StyleFormat font(Map<String, ?> font) {
    return group("font", font);
  }

  /**
   * This format with a pattern fill.
   *
   * @param fill the keys {@code pattern} (required by the engine), {@code foreground} and {@code
   *     background}; null to leave the key out
   * @return the new format
   * @throws IllegalArgumentException the map holds a value of a type the description of this class
   *     does not list, NaN or an infinity
   */
  public StyleFormat fill(Map<String, ?> fill) {
    return group("fill", fill);
  }

  /**
   * This format with borders.
   *
   * @param border the edges {@code left}, {@code right}, {@code top}, {@code bottom} and {@code
   *     diagonal}, each a map of {@code style} and {@code color}, and the booleans {@code
   *     diagonalUp} and {@code diagonalDown}; null to leave the key out
   * @return the new format
   * @throws IllegalArgumentException the map holds a value of a type the description of this class
   *     does not list, NaN or an infinity
   */
  public StyleFormat border(Map<String, ?> border) {
    return group("border", border);
  }

  /**
   * This format with a number format.
   *
   * @param code the number format code, such as {@code #,##0}; null to leave the key out
   * @return the new format
   */
  public StyleFormat numberFormat(String code) {
    return with("numberFormat", code);
  }

  /**
   * This format with an alignment.
   *
   * @param alignment the keys {@code horizontal}, {@code vertical}, {@code wrapText}, {@code
   *     shrinkToFit}, {@code indent} and {@code textRotation}; null to leave the key out
   * @return the new format
   * @throws IllegalArgumentException the map holds a value of a type the description of this class
   *     does not list, NaN or an infinity
   */
  public StyleFormat alignment(Map<String, ?> alignment) {
    return group("alignment", alignment);
  }

  /**
   * This format with a cell protection.
   *
   * @param protection the booleans {@code locked} and {@code hidden}; null to leave the key out
   * @return the new format
   * @throws IllegalArgumentException the map holds a value of a type the description of this class
   *     does not list, NaN or an infinity
   */
  public StyleFormat protection(Map<String, ?> protection) {
    return group("protection", protection);
  }

  private StyleFormat group(String key, Map<String, ?> group) {
    return with(key, group == null ? null : OpValues.map(group, Place.of(key)));
  }

  private StyleFormat with(String key, Object value) {
    Map<String, Object> copy = new LinkedHashMap<>(members);
    if (value == null) {
      copy.remove(key);
    } else {
      copy.put(key, value);
    }
    return new StyleFormat(Collections.unmodifiableMap(copy));
  }
}
