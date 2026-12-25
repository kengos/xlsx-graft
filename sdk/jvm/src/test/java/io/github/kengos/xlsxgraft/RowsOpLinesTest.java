// RowsOpLines: the rows of a row method split into op lines, and the size a line is closed at.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class RowsOpLinesTest {

  private static final String HEAD = "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[";

  @Test
  void rowsThatFitAreOneLineWithTheKeysInOrder() {
    assertEquals(
        Collections.singletonList(
            line(
                "{\"op\":\"appendRows\",\"sheet\":\"S\","
                    + "\"columns\":[{\"type\":\"string\",\"numberFormat\":\"0\"},null],"
                    + "\"rows\":[{\"cells\":[\"a\",1]},{\"row\":5,\"cells\":[null]}]}",
                0)),
        lines(
            new RowsOpLines(
                "appendRows",
                "S",
                Arrays.asList(
                    new Object[] {"a", 1}, map("row", 5, "cells", Collections.singletonList(null))),
                Arrays.asList(map("type", "string", "number_format", "0"), null),
                65_536)));
  }

  @Test
  void emptyRowsAreOneLineWithNoRowsAndEmptyColumnsAreKept() {
    assertEquals(
        Collections.singletonList(
            line("{\"op\":\"replaceRows\",\"sheet\":\"S\",\"columns\":[],\"rows\":[]}", 0)),
        lines(
            new RowsOpLines(
                "replaceRows",
                "S",
                new ArrayList<Object>(),
                new ArrayList<Map<String, Object>>(),
                65_536)));
  }

  @Test
  void nullRowsAreTheValueNullAndANullSheetIsSentAsNull() {
    assertEquals(
        Collections.singletonList(line("{\"op\":\"rows\",\"sheet\":null,\"rows\":null}", 0)),
        lines(new RowsOpLines("rows", null, null, null, 65_536)));
  }

  @Test
  void nextReturnsNullAfterTheLastLine() {
    for (Iterable<?> rows : Arrays.asList(null, numbers(1, 1))) {
      RowsOpLines lines = new RowsOpLines("rows", "S", rows, null, 65_536);
      lines.next();

      assertNull(lines.next());
      assertNull(lines.next());
    }
  }

  @Test
  void aLineIsClosedBeforeTheRowThatWouldMakeTheLineLongerThanTheLimit() {
    // A line of two rows is 62 bytes, one of three rows is 76.
    assertEquals(
        Arrays.asList(
            line(HEAD + "{\"cells\":[1]},{\"cells\":[2]}]}", 0),
            line(HEAD + "{\"cells\":[3]},{\"cells\":[4]}]}", 2),
            line(HEAD + "{\"cells\":[5]}]}", 4)),
        lines(rows(numbers(1, 5), 75)));
  }

  @Test
  void aLineOfExactlyTheLimitIsKeptAndOneByteMoreSplitsTheLine() {
    assertEquals(Arrays.asList(0, 2), firstItems(numbers(1, 3), 62));
    assertEquals(Arrays.asList(0, 1, 2), firstItems(numbers(1, 3), 61));
  }

  @Test
  void theLimitCountsBytesNotCharacters() {
    // A line of one row of "あ" (3 bytes) is 52 bytes, one of two rows 70.
    List<Object> rows = Arrays.<Object>asList(new Object[] {"あ"}, new Object[] {"あ"});

    assertEquals(Arrays.asList(0, 1), firstItems(rows, 69));
    assertEquals(Collections.singletonList(0), firstItems(rows, 70));
  }

  @Test
  void aRowLongerThanTheLimitIsALineOfItsOwnAndNoLineWithoutRowsComesBeforeTheRow() {
    String long40 = String.join("", Collections.nCopies(40, "x"));
    String large = HEAD + "{\"cells\":[\"" + long40 + "\"]}]}";

    assertEquals(
        Arrays.asList(
            line(large, 0),
            line(HEAD + "{\"cells\":[1]}]}", 1),
            line(large, 2),
            line(HEAD + "{\"cells\":[2]}]}", 3)),
        lines(
            rows(
                Arrays.asList(
                    new Object[] {long40},
                    new Object[] {1},
                    new Object[] {long40},
                    new Object[] {2}),
                60)));
  }

  @Test
  void oneElementPastTheLineHasBeenReadWhenALineIsReturned() {
    List<String> read = new ArrayList<>();
    Iterable<Object[]> rows =
        () -> {
          read.add("iterator");
          Iterator<Object> source = numbers(0, 1000).iterator();
          return new Iterator<Object[]>() {
            @Override
            public boolean hasNext() {
              return source.hasNext();
            }

            @Override
            public Object[] next() {
              read.add("next");
              return (Object[]) source.next();
            }
          };
        };
    RowsOpLines lines = new RowsOpLines("rows", "S", rows, null, 62);
    assertEquals(Collections.singletonList("iterator"), read);

    lines.next();

    assertEquals(Arrays.asList("iterator", "next", "next", "next"), read);
  }

  @Test
  void theLinesBeforeARefusedRowAreReturnedAndTheNextCallThrows() {
    List<Object> rows = new ArrayList<>(numbers(1, 3));
    rows.add("ab");
    RowsOpLines lines = rows(rows, 62);

    assertEquals(line(HEAD + "{\"cells\":[1]},{\"cells\":[2]}]}", 0), text(lines.next()));
    IllegalArgumentException refused = assertThrows(IllegalArgumentException.class, lines::next);
    assertEquals(
        "`rows[3]` (the sheet S) is a java.lang.String; a row is an Object[] or an Iterable of"
            + " cells, or a Map with row, height and cells",
        refused.getMessage());
  }

  @Test
  void aValueOfAColumnThatCannotBeSentIsRefusedWithItsPosition() {
    IllegalArgumentException refused =
        assertThrows(
            IllegalArgumentException.class,
            () ->
                new RowsOpLines(
                    "rows",
                    "S",
                    null,
                    Arrays.asList(map(), map("style", Collections.singleton("a"))),
                    65_536));

    assertEquals(
        "`columns[1].style` (the sheet S) is a java.util.Collections$SingletonSet; a value of a map"
            + " is null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double, a Map"
            + " or a List",
        refused.getMessage());
  }

  @Test
  void theLimitIs64KiBOrThePolicysMaxOpsLineBytesWhenThatIsSmaller() {
    assertEquals(65_536, RowsOpLines.limit(null));
    assertEquals(65_536, RowsOpLines.limit(map("maxFormulaBytes", 10)));
    assertEquals(65_536, RowsOpLines.limit(map("maxOpsLineBytes", null)));
    assertEquals(65_535, RowsOpLines.limit(map("maxOpsLineBytes", 65_535)));
    assertEquals(65_536, RowsOpLines.limit(map("maxOpsLineBytes", 65_536)));
    assertEquals(65_536, RowsOpLines.limit(map("maxOpsLineBytes", 65_537)));
    assertEquals(65_536, RowsOpLines.limit(map("maxOpsLineBytes", 1L << 32)));
    assertEquals(1000, RowsOpLines.limit(map("maxOpsLineBytes", BigInteger.valueOf(1000))));
  }

  private static List<Object> numbers(int from, int count) {
    List<Object> rows = new ArrayList<>();
    for (int n = from; n < from + count; n++) {
      rows.add(new Object[] {n});
    }
    return rows;
  }

  private static RowsOpLines rows(Iterable<?> rows, int limit) {
    return new RowsOpLines("rows", "S", rows, null, limit);
  }

  private static List<Object> line(String json, int firstItem) {
    return Arrays.<Object>asList(json, firstItem);
  }

  private static List<Object> text(RowsOpLines.Line line) {
    return line(new String(line.json, StandardCharsets.UTF_8), line.firstItem);
  }

  private static List<List<Object>> lines(RowsOpLines lines) {
    List<List<Object>> all = new ArrayList<>();
    for (RowsOpLines.Line line = lines.next(); line != null; line = lines.next()) {
      all.add(text(line));
    }
    return all;
  }

  private static List<Object> firstItems(Iterable<?> rows, int limit) {
    List<Object> items = new ArrayList<>();
    for (List<Object> line : lines(rows(rows, limit))) {
      items.add(line.get(1));
    }
    return items;
  }
}
