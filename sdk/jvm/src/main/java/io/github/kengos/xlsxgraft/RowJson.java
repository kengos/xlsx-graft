// One element of the rows of a row method as it is sent, an object with the keys row, height and
// cells: the element is a Map of those keys, or the cells alone as an Object[] or an Iterable.

package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;

final class RowJson {

  private RowJson() {}

  /**
   * The row to send for {@code row}. A Map is read as a Map also when it is an Iterable too.
   *
   * @throws IllegalArgumentException {@code row} is not a row, or a value of the row cannot be sent
   */
  static Map<String, Object> of(Object row, Place place) {
    if (row instanceof Map) {
      return OpValues.members(
          (Map<?, ?>) row,
          place,
          (key, value, at) -> key.equals("cells") ? cells(value, at) : OpValues.value(value, at));
    }
    if (row instanceof Object[] || row instanceof Iterable) {
      return Collections.singletonMap("cells", cells(row, place));
    }
    String given = row == null ? "null" : "a " + row.getClass().getTypeName();
    String hint = row instanceof Row ? "; give " + place + ".values()" : "";
    throw new IllegalArgumentException(
        place.subject()
            + " is "
            + given
            + "; a row is an Object[] or an Iterable of cells, or a Map with row, height and cells"
            + hint);
  }

  // The cells, read once. null is sent as null, which the engine refuses. An exception the caller's
  // iterator throws reaches the caller unchanged.
  private static List<Object> cells(Object cells, Place place) {
    if (cells == null) {
      return null;
    }
    Iterable<?> each;
    if (cells instanceof Object[]) {
      each = Arrays.asList((Object[]) cells);
    } else if (cells instanceof Iterable) {
      each = (Iterable<?>) cells;
    } else {
      throw new IllegalArgumentException(
          place.subject()
              + " is a "
              + cells.getClass().getTypeName()
              + "; the cells of a row are null, an Object[] or an Iterable");
    }
    List<Object> sent = new ArrayList<>();
    for (Object cell : each) {
      sent.add(CellJson.of(cell, place.element(sent.size())));
    }
    return sent;
  }
}
