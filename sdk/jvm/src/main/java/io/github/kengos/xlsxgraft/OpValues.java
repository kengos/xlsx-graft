// The values inside a map given for a row, a cell or an option of an op (not the maps of
// WriteSession.rawOp and the policy): each map and list is copied, the keys are written in
// camelCase, and a value of another type than JSON has is refused with its position.

package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

final class OpValues {

  private OpValues() {}

  /** What is sent for one member of a map. */
  interface Member {

    /**
     * The value to send for the member.
     *
     * @param key the member's key in camelCase
     * @param value the member's value, not converted
     * @param place the position of the value; the last key of the position is the caller's key, not
     *     the camelCase key
     */
    Object of(String key, Object value, Place place);
  }

  /** A new map of the members of {@code map}, each value converted by {@link #value}. */
  static Map<String, Object> map(Map<?, ?> map, Place place) {
    return members(map, place, (key, value, at) -> value(value, at));
  }

  /**
   * A new map, in the order of {@code map}, of the keys in camelCase and of what {@code member}
   * returns. Of two keys that are the same in camelCase, the later value stays.
   *
   * @throws IllegalArgumentException a key is not a String, or the map is nested too deeply
   */
  static Map<String, Object> members(Map<?, ?> map, Place place, Member member) {
    bounded(place);
    Map<String, Object> copy = new LinkedHashMap<>();
    for (Map.Entry<?, ?> entry : map.entrySet()) {
      if (!(entry.getKey() instanceof String)) {
        throw new IllegalArgumentException(place.subject() + " has a key that is not a String");
      }
      String key = (String) entry.getKey();
      String camel = camelCase(key);
      copy.put(camel, member.of(camel, entry.getValue(), place.key(key)));
    }
    return copy;
  }

  /**
   * {@code value} as it is sent: null, a String or a Boolean itself, a number checked by {@link
   * NumberArgument#checked}, and a new map or list for a Map or a List.
   *
   * @throws IllegalArgumentException the value, or a value inside the value, is of another type, or
   *     the maps and lists are nested too deeply (a map or list that contains itself)
   */
  static Object value(Object value, Place place) {
    if (value == null || value instanceof String || value instanceof Boolean) {
      return value;
    }
    if (value instanceof Number) {
      return NumberArgument.checked((Number) value, place);
    }
    if (value instanceof Map) {
      return map((Map<?, ?>) value, place);
    }
    if (value instanceof List) {
      bounded(place);
      List<Object> copy = new ArrayList<>();
      for (Object element : (List<?>) value) {
        copy.add(value(element, place.element(copy.size())));
      }
      return copy;
    }
    throw new IllegalArgumentException(
        place.subject()
            + " is a "
            + value.getClass().getTypeName()
            + "; a value of a map is null, a String, a Boolean, a Byte, Short, Integer, Long, Float"
            + " or Double, a Map or a List");
  }

  // Stops the recursion, for a map or list that contains itself, before the thread's stack limit.
  // JsonWriter refuses the same depth with the same message.
  private static void bounded(Place place) {
    if (place.depth() >= Json.MAX_DEPTH) {
      throw new IllegalArgumentException("the JSON nests deeper than " + Json.MAX_DEPTH);
    }
  }

  // Each `_` before a lowercase ASCII letter or an ASCII digit is left out, and that character is
  // written in uppercase: the rule of the Ruby, Python and .NET SDKs.
  private static String camelCase(String key) {
    StringBuilder camel = new StringBuilder(key.length());
    for (int at = 0; at < key.length(); at++) {
      char c = key.charAt(at);
      char next = at + 1 < key.length() ? key.charAt(at + 1) : '\0';
      if (c == '_' && next >= 'a' && next <= 'z') {
        camel.append((char) (next - 'a' + 'A'));
        at++;
      } else if (c == '_' && next >= '0' && next <= '9') {
        camel.append(next);
        at++;
      } else {
        camel.append(c);
      }
    }
    return camel.toString();
  }
}
