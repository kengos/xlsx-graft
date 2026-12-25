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
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

class WriteSessionRowsTest {

  private static final List<Map<String, Object>> AUTO =
      Collections.singletonList(map("type", "auto"));

  private final WriteSpy spy = new WriteSpy();
  private final Writer writer = spy.writer();

  @Test
  void rowsSendsTheRowsOfAnIterableOrAStreamOfAFewRowsAsOneOp() {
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
  void appendRowsSendsTheRowsOfAnIterableOrAStreamOfAFewRowsAsOneOp() throws IOException {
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
  void replaceRowsSendsTheRowsOfAnIterableOrAStreamOfAFewRowsAsOneOp() throws IOException {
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
            "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":null}"),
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
            "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[null],\"rows\":[]}"),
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
            "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[{\"aB\":1}],\"rows\":[]}"),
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
            () -> session.rows("S", rows, columns),
            () -> session.rows("S", stream, columns),
            () -> session.appendRows("S", rows, columns),
            () -> session.appendRows("S", stream, columns),
            () -> session.replaceRows("S", rows, columns),
            () -> session.replaceRows("S", stream, columns))) {
      thrown.add(assertThrows(IllegalStateException.class, call::run).getMessage());
    }

    String ended =
        "the write session has ended: use it inside build, and check whether build started"
            + " asynchronous work and returned without waiting for it";
    assertEquals(Collections.nCopies(6, ended), thrown);
    assertEquals(Arrays.asList(0, 0), Arrays.asList(rows.iterators, columns.iterators));
    assertEquals(1, stream.count());
  }

  @Test
  void whenBuildCatchesTheExceptionOfANanCellTheLaterOpsAreSentAndSaved() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              assertThrows(
                  IllegalArgumentException.class,
                  () ->
                      session.rows("Sheet1", Collections.singletonList(new Object[] {Double.NaN})));
              session.addSheet("Two");
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"Two\"}", "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(result, Collections.singletonList(sheet("Two", true, null, null, null)), 1, 0);
  }

  @Test
  void rowsSends100000RowsInOpLinesOfAtMost65536BytesWithTheOpSheetAndColumnsKeys() {
    Counted<Object[]> rows = new Counted<>(numbers(0, 100_000));

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("Sheet1");
              session.rows("Sheet1", rows, Collections.singletonList(map("type", "number")));
            });

    assertSaved(result, Collections.singletonList(sheet("Sheet1", true, 1, 100_000, null)), 1, 0);
    List<String> lines = opLines("rows");
    assertEquals(28, lines.size());
    assertEquals(65_536, lines.stream().mapToInt(WriteSessionRowsTest::bytes).max().getAsInt());
    String head =
        "{\"op\":\"rows\",\"sheet\":\"Sheet1\",\"columns\":[{\"type\":\"number\"}],\"rows\":[";
    assertEquals(
        Collections.<String>emptyList(),
        lines.stream().filter(line -> !line.startsWith(head)).collect(Collectors.toList()));
    assertEquals(
        LongStream.range(0, 100_000).boxed().collect(Collectors.toList()),
        lines.stream()
            .flatMap(line -> rowsOf(line).stream())
            .map(WriteSessionRowsTest::firstCell)
            .collect(Collectors.toList()));
    List<List<Object>> sizes = firstCellsAndSizes(lines);
    assertEquals(
        Arrays.asList(size(0, 3916), size(3916, 3851), size(7767, 3761)), sizes.subList(0, 3));
    assertEquals(size(98_816, 1184), sizes.get(sizes.size() - 1));
    assertEquals(Arrays.asList(1, 100_000), Arrays.asList(rows.iterators, rows.nexts));
  }

  @Test
  void rowsReadsEachElementOfAStreamOnce() {
    AtomicInteger read = new AtomicInteger();

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("Sheet1");
              session.rows(
                  "Sheet1",
                  IntStream.range(0, 100_000)
                      .mapToObj(n -> new Object[] {n})
                      .peek(row -> read.incrementAndGet()));
            });

    assertSaved(result, Collections.singletonList(sheet("Sheet1", true, 1, 100_000, null)), 1, 0);
    assertEquals(100_000, read.get());
  }

  @Test
  void rowsAreNumberedAcrossOpLinesTheSameWithNoPolicyAndWithAMaxOpsLineBytesOver64KiB() {
    for (Map<String, Object> policy :
        Arrays.<Map<String, Object>>asList(null, map("maxOpsLineBytes", 1_000_000))) {
      WriteSpy recording = new WriteSpy();
      List<Object> rows = new ArrayList<>(numbers(0, 10_000));
      rows.set(8000, map("row", 8001, "cells", Collections.singletonList(8000)));

      Result<WriteOutput> result =
          recording
              .writer(policy)
              .createBytes(
                  session -> {
                    session.addSheet("Sheet1");
                    session.rows("Sheet1", rows);
                  });

      assertSaved(result, Collections.singletonList(sheet("Sheet1", true, 1, 10_000, null)), 1, 0);
      List<String> lines = opLines(recording, "rows");
      assertEquals(
          Arrays.asList(size(0, 3918), size(3918, 3852), size(7770, 2230)),
          firstCellsAndSizes(lines));
      assertTrue(lines.get(2).contains("{\"row\":8001,\"cells\":[8000]}"));
    }
  }

  @Test
  void appendRowsSplitsTheRowsIntoOpLines() throws IOException {
    Result<WriteOutput> result =
        writer.openBytes(merged(), session -> session.appendRows("Sheet1", numbers(0, 10_000)));

    assertSaved(
        result, Collections.singletonList(sheet("Sheet1", false, 9, 10_008, "appendRows")), 4, 0);
    assertEquals(
        Arrays.asList(size(0, 3917), size(3917, 3852), size(7769, 2231)),
        firstCellsAndSizes(opLines("appendRows")));
  }

  @Test
  void replaceRowsSplitsTheRowsIntoOpLines() throws IOException {
    Result<WriteOutput> result =
        writer.openBytes(merged(), session -> session.replaceRows("Sheet1", numbers(0, 10_000)));

    assertSaved(
        result, Collections.singletonList(sheet("Sheet1", false, 1, 10_000, "replaceRows")), 4, 0);
    assertEquals(
        Arrays.asList(size(0, 3917), size(3917, 3852), size(7769, 2231)),
        firstCellsAndSizes(opLines("replaceRows")));
  }

  @Test
  void emptyRowsAreOneOpWithoutRowsWhichRemovesTheRowsOfTheSheet() throws IOException {
    Result<WriteOutput> result =
        writer.openBytes(
            merged(), session -> session.replaceRows("Sheet1", new ArrayList<Object[]>()));

    assertSaved(
        result, Collections.singletonList(sheet("Sheet1", false, null, null, "replaceRows")), 4, 0);
    assertEquals(
        Arrays.asList(
            "{\"op\":\"open\"}",
            "{\"op\":\"replaceRows\",\"sheet\":\"Sheet1\",\"rows\":[]}",
            "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void theEngineStoppingAtTheFirstOpLineStopsTheReadingAndTheStopsItemIsZero() {
    // The rows are bounded, so that a test that never stops reading ends.
    Counted<Object[]> rows =
        new Counted<>(
            () ->
                IntStream.range(0, 1_000_000)
                    .mapToObj(n -> n == 0 ? bogus() : new Object[] {n})
                    .iterator());

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("Sheet1");
              session.rows("Sheet1", rows);
            });

    assertRefused(result, unknownKey(3, "/rows/0/cells/0"), 1, 0);
    assertEquals(Arrays.asList(1, 3918), Arrays.asList(rows.iterators, rows.nexts));
    assertEquals(
        Collections.singletonList(3917),
        opLines("rows").stream().map(line -> rowsOf(line).size()).collect(Collectors.toList()));
  }

  @Test
  void theStopsItemIsTheElementOfTheRowsCountedOverAllTheOpLines() {
    List<Object> rows = new ArrayList<>(numbers(0, 6000));
    rows.set(5000, bogus());

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("Sheet1");
              session.rows("Sheet1", rows);
            });

    assertRefused(result, unknownKey(4, "/rows/1082/cells/0"), 1, 5000);
    assertEquals(
        Arrays.asList(size(0, 3918), size(3918, 2082)), firstCellsAndSizes(opLines("rows")));
  }

  @Test
  void eachOpLineIsSentWhenCompleteAndOneRowPastTheLineStoppedAtIsRead() {
    Counted<Object> rows =
        new Counted<>(
            IntStream.range(0, 300)
                .<Object>mapToObj(n -> n == 150 ? bogus() : new Object[] {1})
                .collect(Collectors.toList()));

    Result<WriteOutput> result =
        spy.writer(map("maxOpsLineBytes", 1000))
            .createBytes(
                session -> {
                  session.addSheet("Sheet1");
                  session.rows("Sheet1", rows);
                });

    assertRefused(result, unknownKey(5, "/rows/14/cells/0"), 1, 150);
    List<String> lines = opLines("rows");
    assertEquals(
        Arrays.asList(68, 68, 67),
        lines.stream().map(line -> rowsOf(line).size()).collect(Collectors.toList()));
    assertEquals(
        Collections.<String>emptyList(),
        lines.stream().filter(line -> bytes(line) > 1000).collect(Collectors.toList()));
    assertEquals(204, rows.nexts);
  }

  @Test
  void aRowLargerThanThePolicysLimitIsSentAloneAndNoMoreRowsAreRead() {
    char[] text = new char[2000];
    Arrays.fill(text, 'x');
    List<Object> all = new ArrayList<>(Collections.nCopies(50, new Object[] {1}));
    all.add(new Object[] {new String(text)});
    all.addAll(Collections.nCopies(5, new Object[] {2}));
    Counted<Object> rows = new Counted<>(all);

    Result<WriteOutput> result =
        spy.writer(map("maxOpsLineBytes", 1000))
            .createBytes(
                session -> {
                  session.addSheet("Sheet1");
                  session.rows("Sheet1", rows);
                });

    assertRefused(
        result,
        error(
            "op_invalid",
            "the line is longer than the 1000 bytes an op may take",
            map("reason", "too_large", "op", "", "hint", "1000"),
            map("line", 4L)),
        1,
        null);
    List<String> lines = opLines("rows");
    assertEquals(
        Arrays.asList(739, 2054),
        lines.stream().map(WriteSessionRowsTest::bytes).collect(Collectors.toList()));
    assertEquals(
        Arrays.asList(50, 1),
        lines.stream().map(line -> rowsOf(line).size()).collect(Collectors.toList()));
    assertEquals(52, rows.nexts);
  }

  @Test
  void onlyTheCompleteOpLinesAreSentWhenTheExceptionOfACellTheSdkRefusesLeavesBuild() {
    IllegalArgumentException thrown =
        assertThrows(
            IllegalArgumentException.class,
            () ->
                writer.createBytes(
                    session -> {
                      session.addSheet("Sheet1");
                      session.rows("Sheet1", withABadCell());
                    }));

    assertEquals(BAD_CELL, thrown.getMessage());
    assertOnlyTheFirstOpLineSent();
  }

  @Test
  void onlyTheCompleteOpLinesAreSentWhenTheIteratorsExceptionLeavesBuild() {
    IllegalStateException failure = new IllegalStateException("the source failed");

    assertSame(
        failure,
        assertThrows(
            IllegalStateException.class,
            () ->
                writer.createBytes(
                    session -> {
                      session.addSheet("Sheet1");
                      session.rows("Sheet1", failingAfter4000Rows(failure));
                    })));
    assertOnlyTheFirstOpLineSent();
  }

  @Test
  void theCompleteOpLinesAndNoLaterRowAreSavedWhenBuildCatchesABadCell() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("Sheet1");
              assertEquals(
                  BAD_CELL,
                  assertThrows(
                          IllegalArgumentException.class,
                          () -> session.rows("Sheet1", withABadCell()))
                      .getMessage());
            });

    assertSaved(result, Collections.singletonList(sheet("Sheet1", true, 1, 3918, null)), 1, 0);
    assertEquals(Collections.singletonList(size(0, 3918)), firstCellsAndSizes(opLines("rows")));
  }

  @Test
  void theCompleteOpLinesAndNoLaterRowAreSavedWhenBuildCatchesTheIteratorsException() {
    IllegalStateException failure = new IllegalStateException("the source failed");

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("Sheet1");
              assertSame(
                  failure,
                  assertThrows(
                      IllegalStateException.class,
                      () -> session.rows("Sheet1", failingAfter4000Rows(failure))));
            });

    assertSaved(result, Collections.singletonList(sheet("Sheet1", true, 1, 3918, null)), 1, 0);
    assertEquals(Collections.singletonList(size(0, 3918)), firstCellsAndSizes(opLines("rows")));
  }

  @Test
  void theStopsItemIsNullForARowsOpThatRawOpWrote() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("Sheet1");
              session.rawOp(
                  map(
                      "op",
                      "rows",
                      "sheet",
                      "Sheet1",
                      "rows",
                      Collections.singletonList(
                          map("cells", Collections.singletonList(map("bogus", 1))))));
            });

    assertRefused(result, unknownKey(3, "/rows/0/cells/0"), 1, null);
  }

  private static final String BAD_CELL =
      "`rows[3950][0]` (the sheet Sheet1) is a java.lang.Object; a cell is null, a String, a"
          + " Boolean, a Byte, Short, Integer, Long, Float or Double, a LocalDate, LocalTime,"
          + " LocalDateTime, OffsetDateTime, ZonedDateTime or Duration, a CellError or a Map (a"
          + " tagged cell, as Cell.date and the like return); convert rows[3950][0] to one of"
          + " these, such as a String";

  private static final class Counted<T> implements Iterable<T> {

    private final Iterable<T> elements;
    int iterators;
    int nexts;

    Counted(Iterable<T> elements) {
      this.elements = elements;
    }

    @Override
    public Iterator<T> iterator() {
      iterators++;
      Iterator<T> source = elements.iterator();
      return new Iterator<T>() {
        @Override
        public boolean hasNext() {
          return source.hasNext();
        }

        @Override
        public T next() {
          nexts++;
          return source.next();
        }
      };
    }
  }

  // One row of one cell, the number itself, for each number from `from`.
  private static List<Object[]> numbers(int from, int count) {
    return IntStream.range(from, from + count)
        .mapToObj(n -> new Object[] {n})
        .collect(Collectors.toList());
  }

  // A row whose cell the engine refuses (unknown_key).
  private static Object[] bogus() {
    return new Object[] {map("bogus", 1)};
  }

  // 4,000 rows of which the row at index 3950 has a cell that cannot be written.
  private static List<Object> withABadCell() {
    List<Object> rows = new ArrayList<>(numbers(0, 4000));
    rows.set(3950, new Object[] {new Object()});
    return rows;
  }

  // 4,000 rows, after which next() throws `failure`.
  private static Iterable<Object[]> failingAfter4000Rows(IllegalStateException failure) {
    return () ->
        IntStream.range(0, 4001)
            .mapToObj(
                n -> {
                  if (n == 4000) {
                    throw failure;
                  }
                  return new Object[] {n};
                })
            .iterator();
  }

  private void assertOnlyTheFirstOpLineSent() {
    assertEquals(2, spy.chunks.size());
    assertEquals(
        "{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"Sheet1\"}\n", spy.chunks.get(0));
    assertEquals(Collections.singletonList(size(0, 3918)), firstCellsAndSizes(opLines("rows")));
    assertEquals(Arrays.asList("bytes", "send", "send", "close"), spy.calls);
  }

  private static Diagnostic unknownKey(long line, String pointer) {
    return error(
        "op_invalid",
        "the op has a key it does not take",
        map("reason", "unknown_key", "op", "rows", "hint", ""),
        map("line", line, "pointer", pointer));
  }

  private List<String> opLines(String op) {
    return opLines(spy, op);
  }

  private static List<String> opLines(WriteSpy spy, String op) {
    return spy.lines().stream()
        .filter(line -> line.startsWith("{\"op\":\"" + op + "\""))
        .collect(Collectors.toList());
  }

  private static int bytes(String line) {
    return line.getBytes(StandardCharsets.UTF_8).length;
  }

  private static List<?> rowsOf(String line) {
    try {
      Map<?, ?> op = (Map<?, ?>) Json.parse(line.getBytes(StandardCharsets.UTF_8));
      return (List<?>) op.get("rows");
    } catch (Json.UnreadableException unreadable) {
      throw new AssertionError(unreadable);
    }
  }

  private static Object firstCell(Object row) {
    return ((List<?>) ((Map<?, ?>) row).get("cells")).get(0);
  }

  // For each op line: the first cell of its first row, and how many rows it holds.
  private static List<List<Object>> firstCellsAndSizes(List<String> lines) {
    return lines.stream()
        .map(
            line -> {
              List<?> rows = rowsOf(line);
              return Arrays.asList(firstCell(rows.get(0)), rows.size());
            })
        .collect(Collectors.toList());
  }

  private static List<Object> size(long firstCell, int rows) {
    return Arrays.<Object>asList(firstCell, rows);
  }

  private static byte[] merged() throws IOException {
    return Files.readAllBytes(Repo.ROOT.resolve("fixtures/merged.xlsx"));
  }
}
