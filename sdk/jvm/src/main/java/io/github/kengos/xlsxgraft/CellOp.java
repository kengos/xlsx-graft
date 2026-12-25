// The op that WriteSession's cell methods write for a value: op, sheet, at, the members of the
// tagged cell (TaggedCell) and replaceFormat.

package io.github.kengos.xlsxgraft;

import java.util.Arrays;
import java.util.List;
import java.util.Map;

final class CellOp {

  // The keys the cell op sets itself, which a Map given as the value must not have.
  private static final List<String> KEYS = Arrays.asList("op", "sheet", "at");

  private CellOp() {}

  /**
   * The op. A {@code replaceFormat} that is not null is sent in place of the key {@code
   * replaceFormat} of a Map given as {@code value}.
   *
   * @throws IllegalArgumentException the value cannot be sent, is a Map with the key {@code op},
   *     {@code sheet} or {@code at}, or is a Map with the key {@code style} while {@code style} is
   *     given
   */
  static OpMap of(String sheet, String at, Object value, String style, Boolean replaceFormat) {
    Place place = Place.of("value", "cell " + at + " of the sheet " + sheet);
    Map<String, Object> members = TaggedCell.members(value, style, place);
    for (String key : KEYS) {
      if (members.containsKey(key)) {
        throw new IllegalArgumentException(
            place.subject() + " is a Map with the key " + key + ", which the cell op sets");
      }
    }
    return OpMap.of("cell")
        .required("sheet", sheet)
        .required("at", at)
        .all(members)
        .optional("replaceFormat", replaceFormat);
  }
}
