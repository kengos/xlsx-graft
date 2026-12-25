// The row methods of WriteSession, called through Writer's public methods with the real engine: the
// NDJSON lines the SDK sends, what it reads of the rows, and the result.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriteOutputs.assertRefused;
import static io.github.kengos.xlsxgraft.WriteOutputs.assertSaved;
import static io.github.kengos.xlsxgraft.WriteOutputs.error;
import static io.github.kengos.xlsxgraft.WriteOutputs.sheet;
import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.IOException;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

class WriteSessionRowsTest {

  private static final List<Map<String, Object>> AUTO =
      Collections.singletonList(map("type", "auto"));

  private final WriteSpy spy = new WriteSpy();
  private final Writer writer = spy.writer();

  @Test
  void rowsSendsTheRowsOfAnIterableOrAStreamAsOneOp() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.rows(
                  "S",
                  Arrays.asList(
                      new Object[] {"a", null},
                      Arrays.asList(true),
                      map("row", 5, "height", 30, "cells", Arrays.asList(map("string", "x"))),
                      new Object[0]));
              session.rows("S", Collections.singletonList(new Object[] {1}), AUTO);
              session.rows("S", Stream.<Object[]>of(new Object[] {2}));
              session.rows("S", Stream.of(Arrays.asList(3)), AUTO);
              session.rows("S", new ArrayList<Object[]>(), null);
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[{\"cells\":[\"a\",null]},{\"cells\":[true]},"
                + "{\"row\":5,\"height\":30,\"cells\":[{\"string\":\"x\"}]},{\"cells\":[]}]}",
            "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[{\"type\":\"auto\"}],"
                + "\"rows\":[{\"cells\":[1]}]}",
            "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[{\"cells\":[2]}]}",
            "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[{\"type\":\"auto\"}],"
                + "\"rows\":[{\"cells\":[3]}]}",
            "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[]}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(result, Collections.singletonList(sheet("S", true, 1, 9, null)), 1, 0);
  }

  @Test
  void appendRowsSendsTheRowsOfAnIterableOrAStreamAsOneOp() throws IOException {
    Result<WriteOutput> result =
        writer.openBytes(
            merged(),
            session -> {
              session.appendRows("Sheet1", Collections.singletonList(new Object[] {"a"}));
              session.appendRows("Sheet1", Collections.singletonList(new Object[] {"b"}), AUTO);
              session.appendRows("Sheet1", Stream.<Object[]>of(new Object[] {"c"}));
              session.appendRows("Sheet1", Stream.<Object[]>of(new Object[] {"d"}), AUTO);
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"open\"}",
            "{\"op\":\"appendRows\",\"sheet\":\"Sheet1\",\"rows\":[{\"cells\":[\"a\"]}]}",
            "{\"op\":\"appendRows\",\"sheet\":\"Sheet1\",\"columns\":[{\"type\":\"auto\"}],"
                + "\"rows\":[{\"cells\":[\"b\"]}]}",
            "{\"op\":\"appendRows\",\"sheet\":\"Sheet1\",\"rows\":[{\"cells\":[\"c\"]}]}",
            "{\"op\":\"appendRows\",\"sheet\":\"Sheet1\",\"columns\":[{\"type\":\"auto\"}],"
                + "\"rows\":[{\"cells\":[\"d\"]}]}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(
        result, Collections.singletonList(sheet("Sheet1", false, 9, 12, "appendRows")), 4, 0);
  }

  @Test
  void replaceRowsSendsTheRowsOfAnIterableOrAStreamAsOneOp() throws IOException {
    Result<WriteOutput> result =
        writer.openBytes(
            merged(),
            session -> {
              session.replaceRows("Sheet1", Collections.singletonList(new Object[] {"a"}));
              session.replaceRows("Sheet1", Collections.singletonList(new Object[] {"b"}), AUTO);
              session.replaceRows("Sheet1", Stream.<Object[]>of(new Object[] {"c"}));
              session.replaceRows("Sheet1", Stream.<Object[]>of(new Object[] {"d"}), AUTO);
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"open\"}",
            "{\"op\":\"replaceRows\",\"sheet\":\"Sheet1\",\"rows\":[{\"cells\":[\"a\"]}]}",
            "{\"op\":\"replaceRows\",\"sheet\":\"Sheet1\",\"columns\":[{\"type\":\"auto\"}],"
                + "\"rows\":[{\"cells\":[\"b\"]}]}",
            "{\"op\":\"replaceRows\",\"sheet\":\"Sheet1\",\"rows\":[{\"cells\":[\"c\"]}]}",
            "{\"op\":\"replaceRows\",\"sheet\":\"Sheet1\",\"columns\":[{\"type\":\"auto\"}],"
                + "\"rows\":[{\"cells\":[\"d\"]}]}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(
        result, Collections.singletonList(sheet("Sheet1", false, 1, 4, "replaceRows")), 4, 0);
  }

  @Test
  void aNullIterableGivenAsTheRowsIsSentAsNull() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.rows("S", (Iterable<Object[]>) null);
            });

    assertNullRowsRefused(result);
  }

  @Test
  void aNullStreamGivenAsTheRowsIsSentAsNull() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.rows("S", (Stream<?>) null);
            });

    assertNullRowsRefused(result);
  }

  private void assertNullRowsRefused(Result<WriteOutput> result) {
    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":null}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op has a value that is not an array",
            map("reason", "wrong_type", "op", "rows", "hint", "an array"),
            map("line", 3L, "pointer", "/rows")),
        1);
  }

  @Test
  void aColumnThatIsNullIsSentAsNull() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.rows("S", new ArrayList<Object[]>(), Collections.singletonList(null));
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[null],\"rows\":[]}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op is not a JSON object",
            map("reason", "not_object", "op", "rows", "hint", ""),
            map("line", 3L, "pointer", "/columns/0")),
        1);
  }

  @Test
  void aColumnIsSentWithItsKeysInCamelCase() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.rows("S", new ArrayList<Object[]>(), Arrays.asList(map("a_b", 1)));
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[{\"aB\":1}],\"rows\":[]}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op has a key it does not take",
            map("reason", "unknown_key", "op", "rows", "hint", ""),
            map("line", 3L, "pointer", "/columns/0/aB")),
        1);
  }

  @Test
  void anElementThatIsNotARowThrowsAndCountsAsACall() {
    List<String> thrown = new ArrayList<>();

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              for (Object row : Arrays.<Object>asList("ab", 5, null)) {
                thrown.add(
                    assertThrows(
                            IllegalArgumentException.class,
                            () -> session.rows("S", Arrays.asList(new Object[] {1}, row)))
                        .getMessage());
              }
              session.styleCell("S", "A1", "Missing");
            });

    String tail =
        "; a row is an Object[] or an Iterable of cells, or a Map with row, height and cells";
    assertEquals(
        Arrays.asList(
            "`rows[1]` (the sheet S) is a java.lang.String" + tail,
            "`rows[1]` (the sheet S) is a java.lang.Integer" + tail,
            "`rows[1]` (the sheet S) is null" + tail),
        thrown);
    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A1\",\"style\":\"Missing\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op names a style that no earlier `style` op declared",
            map("reason", "style_undeclared", "op", "cell", "hint", ""),
            map("line", 3L, "pointer", "/style")),
        4);
  }

  @Test
  void aStreamIsNotClosed() {
    List<String> closed = new ArrayList<>();
    Stream<Object[]> rows =
        Stream.<Object[]>of(new Object[] {1}).onClose(() -> closed.add("closed"));

    writer.createBytes(
        session -> {
          session.addSheet("S");
          session.rows("S", rows);
        });

    assertEquals(Collections.<String>emptyList(), closed);
  }

  @Test
  void anExceptionTheRowsIteratorThrowsIsThrownByCreateBytesAsTheSameInstanceAndNoSaveIsSent() {
    IllegalStateException failure = new IllegalStateException("the source is gone");
    Iterable<Object[]> failing =
        () -> {
          throw failure;
        };

    assertSame(
        failure,
        assertThrows(
            IllegalStateException.class,
            () ->
                writer.createBytes(
                    session -> {
                      session.addSheet("S");
                      session.rows("S", failing);
                    })));
    assertSame(
        failure,
        assertThrows(
            IllegalStateException.class,
            () ->
                writer.createBytes(
                    session ->
                        session.rows(
                            "S",
                            Stream.of(1)
                                .map(
                                    n -> {
                                      throw failure;
                                    })))));
    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"create\"}"),
        spy.lines());
  }

  @Test
  void onceTheSessionHasStoppedTheRowMethodsReadNothingAndSendNothing() {
    Counted<Object[]> rows = new Counted<>(Collections.singletonList(new Object[] {1}));
    Counted<Map<String, Object>> columns = new Counted<>(AUTO);
    Stream<Object[]> stream = Stream.<Object[]>of(new Object[] {1});

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              // The engine has not received this op when the first row method is called.
              session.rawOp(map("op", "addSheet"));
              session.rows("S", rows);
              session.rows("S", rows, columns);
              session.rows("S", stream);
              session.appendRows("S", rows);
              session.appendRows("S", rows, columns);
              session.appendRows("S", stream);
              session.appendRows("S", stream, columns);
              session.replaceRows("S", rows);
              session.replaceRows("S", rows, columns);
              session.replaceRows("S", stream);
              session.replaceRows("S", stream, columns);
              session.rows("S", stream, columns);
            });

    assertEquals(Arrays.asList(0, 0), Arrays.asList(rows.iterators, columns.iterators));
    assertEquals(1, stream.count());
    assertEquals(Arrays.asList("{\"op\":\"create\"}", "{\"op\":\"addSheet\"}"), spy.lines());
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op has no `name`",
            map("reason", "required", "op", "addSheet", "hint", "name"),
            map("line", 2L, "pointer", "")),
        0);
  }

  @Test
  void aRowMethodCalledAfterBuildReturnedThrowsIllegalStateAndReadsNeitherTheRowsNorTheColumns() {
    List<WriteSession> kept = new ArrayList<>();
    writer.createBytes(
        session -> {
          session.addSheet("S");
          kept.add(session);
        });
    WriteSession session = kept.get(0);
    Counted<Object[]> rows = new Counted<>(Collections.singletonList(new Object[] {1}));
    Counted<Map<String, Object>> columns = new Counted<>(AUTO);
    Stream<Object[]> stream = Stream.<Object[]>of(new Object[] {1});
    List<String> thrown = new ArrayList<>();

    for (Runnable call :
        Arrays.<Runnable>asList(
            () -> session.rows("S", rows, columns), () -> session.rows("S", stream, columns))) {
      thrown.add(assertThrows(IllegalStateException.class, call::run).getMessage());
    }

    String ended =
        "the write session has ended: use it inside build, and check whether build started"
            + " asynchronous work and returned without waiting for it";
    assertEquals(Arrays.asList(ended, ended), thrown);
    assertEquals(Arrays.asList(0, 0), Arrays.asList(rows.iterators, columns.iterators));
    assertEquals(1, stream.count());
  }

  private static final class Counted<T> implements Iterable<T> {

    private final List<T> elements;
    int iterators;

    Counted(List<T> elements) {
      this.elements = elements;
    }

    @Override
    public Iterator<T> iterator() {
      iterators++;
      return elements.iterator();
    }
  }

  private static byte[] merged() throws IOException {
    return Files.readAllBytes(Repo.ROOT.resolve("fixtures/merged.xlsx"));
  }
}
