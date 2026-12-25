package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigDecimal;
import java.nio.file.Paths;
import java.time.LocalDate;
import java.util.AbstractMap;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

class RowJsonTest {

  private static final String ROW =
      "; a row is an Object[] or an Iterable of cells, or a Map with row, height and cells";
  private static final String CELL =
      "; a cell is null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double, a"
          + " LocalDate, LocalTime, LocalDateTime, OffsetDateTime, ZonedDateTime or Duration, a"
          + " CellError or a Map (a tagged cell, as Cell.date and the like return); ";

  // A row that is both a Map and an Iterable: sent as a Map.
  private static final class IterableMap extends AbstractMap<String, Object>
      implements Iterable<Object> {

    @Override
    public Set<Map.Entry<String, Object>> entrySet() {
      return Collections.singletonMap("row", (Object) 2).entrySet();
    }

    @Override
    public Iterator<Object> iterator() {
      return Collections.singletonList((Object) 1).iterator();
    }
  }

  @Test
  void anArrayOrAnIterableIsTheCellsOfARow() {
    assertEquals("{\"cells\":[1,null,\"a\"]}", written(new Object[] {1, null, "a"}));
    assertEquals("{\"cells\":[\"a\",\"b\"]}", written(new String[] {"a", "b"}));
    assertEquals("{\"cells\":[1,2]}", written(Arrays.asList(1, 2)));
    assertEquals("{\"cells\":[]}", written(new Object[0]));
  }

  @Test
  void anIterableThatIsNotAListIsReadOnce() {
    List<String> calls = new ArrayList<>();
    Iterable<Object> cells =
        () -> {
          calls.add("iterator");
          return Arrays.<Object>asList(1, 2).iterator();
        };

    assertEquals("{\"cells\":[1,2]}", written(cells));
    assertEquals(Collections.singletonList("iterator"), calls);
  }

  @Test
  void aMapIsARowWhoseCellsAreAnArrayOrAnIterable() {
    Iterable<Object> iterable = () -> Arrays.<Object>asList(1).iterator();

    assertEquals(
        "{\"row\":2,\"height\":30,\"cells\":[1]}",
        written(map("row", 2, "height", 30, "cells", new Object[] {1})));
    assertEquals("{\"cells\":[1]}", written(map("cells", iterable)));
    assertEquals("{\"cells\":null}", written(map("cells", null)));
    assertEquals(
        "{\"someKey\":[{\"aB\":1}]}", written(map("some_key", Arrays.asList(map("a_b", 1)))));
    assertEquals("{\"row\":2}", written(new IterableMap()));
  }

  @Test
  void eachCellIsConvertedAsACellValue() {
    Object[] cells = {LocalDate.of(2026, 12, 15), new CellError("#N/A"), map("row_height", 1)};
    String sent = "[{\"date\":\"2026-12-15\"},{\"error\":\"#N/A\"},{\"rowHeight\":1}]";

    assertEquals("{\"cells\":" + sent + "}", written(cells));
    assertEquals("{\"cells\":" + sent + "}", written(map("cells", cells)));
  }

  @Test
  void aValueOfARowMapOtherThanTheCellsIsAValueOfAMap() {
    assertEquals(
        "`rows[3].height` is a java.math.BigDecimal; give a Byte, Short, Integer, Long, Float or"
            + " Double, such as rows[3].height.doubleValue()",
        refused(map("height", BigDecimal.ONE)));
  }

  @Test
  void aCellThatCannotBeSentIsNamedByItsPosition() {
    assertEquals(
        "`rows[3][1]` is a java.lang.StringBuilder"
            + CELL
            + "convert rows[3][1] to one of these, such as a String",
        refused(new Object[] {1, new StringBuilder()}));
    assertEquals(
        "`rows[3].cells[1]` is a java.lang.StringBuilder"
            + CELL
            + "convert rows[3].cells[1] to one of these, such as a String",
        refused(map("cells", Arrays.asList(1, new StringBuilder()))));
    assertEquals(
        "`rows[3][0]` is a sun.nio.fs.UnixPath"
            + CELL
            + "convert rows[3][0] to one of these, such as a String",
        refused(Paths.get("a", "b")));
  }

  @Test
  void anElementThatIsNotARowIsRefused() {
    assertEquals("`rows[3]` is null" + ROW, refused(null));
    assertEquals("`rows[3]` is a java.lang.String" + ROW, refused("a"));
    assertEquals("`rows[3]` is a java.lang.Integer" + ROW, refused(1));
    assertEquals("`rows[3]` is a int[]" + ROW, refused(new int[] {1}));
    Stream<Object> stream = Stream.empty();
    assertEquals("`rows[3]` is a " + stream.getClass().getName() + ROW, refused(stream));
    assertEquals(
        "`rows[3]` is a io.github.kengos.xlsxgraft.Row" + ROW + "; give rows[3].values()",
        refused(new Row(1, Arrays.<Object>asList(1.0))));
  }

  @Test
  void theCellsOfARowMapThatAreNeitherAnArrayNorAnIterableAreRefused() {
    String taken = "; the cells of a row are null, an Object[] or an Iterable";

    assertEquals(
        "`rows[3].cells` is a java.util.LinkedHashMap" + taken, refused(map("cells", map())));
    assertEquals("`rows[3].cells` is a java.lang.String" + taken, refused(map("cells", "a")));
    assertEquals("`rows[3].cells` is a int[]" + taken, refused(map("cells", new int[0])));
  }

  @Test
  void anExceptionOfTheIteratorOfTheCallerIsThrownAsTheSameInstance() {
    for (RuntimeException thrown :
        new RuntimeException[] {new IllegalStateException(), new IllegalArgumentException()}) {
      Iterable<Object> cells =
          () -> {
            throw thrown;
          };

      assertSame(thrown, assertThrows(RuntimeException.class, () -> written(cells)));
      assertSame(thrown, assertThrows(RuntimeException.class, () -> written(map("cells", cells))));
    }
  }

  @Test
  void anExceptionThrownByNextInTheMiddleOfTheCellsIsThrownAsTheSameInstance() {
    IllegalArgumentException thrown = new IllegalArgumentException();
    Iterable<Object> cells =
        () ->
            Stream.of(1, 2)
                .<Object>map(
                    cell -> {
                      if (cell == 2) {
                        throw thrown;
                      }
                      return cell;
                    })
                .iterator();

    assertSame(thrown, assertThrows(RuntimeException.class, () -> written(cells)));
    assertSame(thrown, assertThrows(RuntimeException.class, () -> written(map("cells", cells))));
  }

  private static Map<String, Object> map(Object... pairs) {
    Map<String, Object> map = new LinkedHashMap<>();
    for (int at = 0; at < pairs.length; at += 2) {
      map.put((String) pairs[at], pairs[at + 1]);
    }
    return map;
  }

  private static String written(Object row) {
    return JsonWriter.write(RowJson.of(row, Place.of("rows").element(3)));
  }

  private static String refused(Object row) {
    return assertThrows(IllegalArgumentException.class, () -> written(row)).getMessage();
  }
}
