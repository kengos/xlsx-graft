// The op that WriteSession's row methods write: op, sheet, columns and rows, with all the rows of
// the call in the one op.

package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

final class RowsOp {

  private RowsOp() {}

  /**
   * Makes the op. Reads {@code rows} once and {@code columns} once. Null {@code columns} is not
   * sent; null {@code rows} is sent as {@code null}, which the engine refuses.
   *
   * @throws IllegalArgumentException an element of {@code rows} is not a row, or a value of a row
   *     or a column cannot be sent
   */
  static OpMap of(
      String op, String sheet, Iterable<?> rows, Iterable<? extends Map<String, ?>> columns) {
    String context = "the sheet " + sheet;
    return OpMap.of(op)
        .required("sheet", sheet)
        .optional("columns", columns(columns, Place.of("columns", context)))
        .required("rows", rows(rows, Place.of("rows", context)));
  }

  private static List<Object> columns(Iterable<? extends Map<String, ?>> columns, Place place) {
    if (columns == null) {
      return null;
    }
    List<Object> sent = new ArrayList<>();
    for (Map<String, ?> column : columns) {
      sent.add(column == null ? null : OpValues.map(column, place.element(sent.size())));
    }
    return sent;
  }

  private static List<Object> rows(Iterable<?> rows, Place place) {
    if (rows == null) {
      return null;
    }
    List<Object> sent = new ArrayList<>();
    for (Object row : rows) {
      sent.add(RowJson.of(row, place.element(sent.size())));
    }
    return sent;
  }
}
