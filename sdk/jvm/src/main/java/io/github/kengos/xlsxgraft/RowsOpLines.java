// Splits the rows of a rows, appendRows or replaceRows op into the lines of one or more ops of the
// same name on the same sheet, so that the rows are read one at a time and no line grows with the
// number of rows. A line is closed before the row that would make the line longer than the limit; a
// row that alone makes a line longer than the limit is a line of its own, and the engine decides
// whether that line is too large. The engine numbers a row that leaves out "row" after the row
// before it, also when that row is in the op line before, so splitting the rows changes no row
// number.

package io.github.kengos.xlsxgraft;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Map;

final class RowsOpLines {

  private static final int LIMIT_BYTES = 64 << 10;

  private final byte[] head;
  // Null when the rows given are null.
  private final Iterator<?> rows;
  private final Place place;
  private final int limit;
  // How many elements of the rows have been read.
  private int read;
  // The JSON of a row that was read but did not fit in the line returned last.
  private byte[] pending;
  private boolean ended;

  /** One op line, without a line break. */
  static final class Line {

    final byte[] json;

    /** Which element of the rows the first row of the line is, from 0; 0 for a line with no row. */
    final int firstItem;

    private Line(byte[] json, int firstItem) {
      this.json = json;
      this.firstItem = firstItem;
    }
  }

  /**
   * The most bytes a line may have: 64 KiB, or the policy's {@code maxOpsLineBytes} when that is
   * smaller. {@code policy} is one the engine takes, or null.
   */
  static int limit(Map<String, ?> policy) {
    Object maximum = policy == null ? null : policy.get("maxOpsLineBytes");
    return maximum == null
        ? LIMIT_BYTES
        : (int) Math.min(LIMIT_BYTES, ((Number) maximum).longValue());
  }

  /**
   * Reads {@code columns} once and calls {@code rows.iterator()} once; no element of {@code rows}
   * is read before {@link #next}. Null {@code columns} is not sent; null {@code rows} is sent as
   * {@code null}, which the engine refuses.
   *
   * @throws IllegalArgumentException a value of the sheet or of a column cannot be sent
   */
  RowsOpLines(
      String op,
      String sheet,
      Iterable<?> rows,
      Iterable<? extends Map<String, ?>> columns,
      int limit) {
    String context = "the sheet " + sheet;
    this.head =
        head(
            OpMap.of(op)
                .required("sheet", sheet)
                .optional("columns", columns(columns, Place.of("columns", context))));
    this.place = Place.of("rows", context);
    this.rows = rows == null ? null : rows.iterator();
    this.limit = limit;
  }

  /**
   * The next line, or null after the last one. When a line that is not the last is returned, one
   * element of the rows past the line has been read. Empty rows give one line with no row.
   *
   * @throws IllegalArgumentException an element is not a row, or a value of the row cannot be sent
   */
  Line next() {
    if (ended) {
      return null;
    }
    ByteArrayOutputStream line = new ByteArrayOutputStream();
    write(line, head);
    if (rows == null) {
      ended = true;
      write(line, ascii("null}"));
      return new Line(line.toByteArray(), 0);
    }
    line.write('[');
    int first = pending == null ? read : read - 1;
    boolean holdsRow = pending != null;
    if (holdsRow) {
      write(line, pending);
      pending = null;
    }
    while (rows.hasNext()) {
      byte[] row = OpJson.line(RowJson.of(rows.next(), place.element(read)));
      read++;
      // 3 more bytes: the "," before the row and the "]}" that ends the line.
      if (holdsRow && (long) line.size() + row.length + 3 > limit) {
        pending = row;
        return ended(line, first);
      }
      if (holdsRow) {
        line.write(',');
      }
      write(line, row);
      holdsRow = true;
    }
    ended = true;
    return ended(line, first);
  }

  private static Line ended(ByteArrayOutputStream line, int first) {
    write(line, ascii("]}"));
    return new Line(line.toByteArray(), first);
  }

  // The object up to the value of "rows".
  private static byte[] head(OpMap op) {
    byte[] object = OpJson.line(op.members());
    ByteArrayOutputStream head = new ByteArrayOutputStream();
    // Without the closing brace of the object.
    head.write(object, 0, object.length - 1);
    write(head, ascii(",\"rows\":"));
    return head.toByteArray();
  }

  private static byte[] ascii(String text) {
    return text.getBytes(StandardCharsets.US_ASCII);
  }

  private static void write(ByteArrayOutputStream to, byte[] bytes) {
    to.write(bytes, 0, bytes.length);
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
}
