// The members a cell op gets for the cell's value and style: the members of a tagged cell (a Map,
// or a date, a time, a Duration or a CellError), or the key "value" for another value.

package io.github.kengos.xlsxgraft;

import java.util.LinkedHashMap;
import java.util.Map;

final class TaggedCell {

  private TaggedCell() {}

  /**
   * A new map of the members, to put into the op's map.
   *
   * @param value the cell's value; null is sent as {@code "value":null}
   * @param style the name of the cell's style; null to send no {@code style} key
   * @param place the position of {@code value} in the caller's arguments
   * @throws IllegalArgumentException the value cannot be sent, or is a map with the key {@code
   *     style} while {@code style} is given
   */
  @SuppressWarnings("unchecked") // CellJson.of returns only maps with String keys.
  static Map<String, Object> members(Object value, String style, Place place) {
    Object sent = CellJson.of(value, place);
    Map<String, Object> members;
    if (sent instanceof Map) {
      members = (Map<String, Object>) sent;
    } else {
      members = new LinkedHashMap<>();
      members.put("value", sent);
    }
    if (style != null) {
      if (members.containsKey("style")) {
        throw new IllegalArgumentException(
            place.subject()
                + " is a Map with the key style and the style argument is given too; give only one"
                + " of them");
      }
      members.put("style", style);
    }
    return members;
  }
}
