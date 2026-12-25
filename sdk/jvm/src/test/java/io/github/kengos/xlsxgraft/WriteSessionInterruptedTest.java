// A write session in which an Error is thrown while the SDK holds or sends an op, called through
// Writer's public methods with the real engine. WriteSpy throws the Error after the engine's send
// returned, so the SDK still holds lines the engine took.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriteOutputs.assertSaved;
import static io.github.kengos.xlsxgraft.WriteOutputs.sheet;
import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertAll;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import org.junit.jupiter.api.Test;

class WriteSessionInterruptedTest {

  private static final String INTERRUPTED =
      "an error interrupted the write session while it held or sent an op, so nothing is saved;"
          + " run the whole write again";

  private static final String ENDED =
      "the write session has ended: use it inside build, and check whether build started"
          + " asynchronous work and returned without waiting for it";

  private static final String ROWS =
      "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[{\"cells\":[\"a\"]}]}";

  private final WriteSpy spy = new WriteSpy();
  private final Writer writer = spy.writer();
  private final OutOfMemoryError failure = new OutOfMemoryError("thrown by the test");

  @Test
  void whenBuildCatchesTheErrorNoLineIsSentAgainAndTheWritersMethodThrows() {
    List<Object> caught = new ArrayList<>();
    List<Throwable> later = new ArrayList<>();
    List<Object> stopped = new ArrayList<>();
    List<Integer> iterators = new ArrayList<>();
    Iterable<Object[]> rows =
        () -> {
          iterators.add(1);
          return Collections.<Object[]>emptyList().iterator();
        };
    String[] result = new String[1];
    Throwable[] thrown = new Throwable[1];

    try {
      Result<WriteOutput> returned =
          writer.createBytes(
              session -> {
                holdOneRow(session);
                throwAfterTheNextSend();
                caught.add(assertThrows(OutOfMemoryError.class, session::stopped));
                later.add(thrownBy(() -> session.rawOp(map("op", "addSheet", "name", "T"))));
                later.add(thrownBy(() -> session.addSheet("U")));
                later.add(thrownBy(() -> session.rows("S", rows)));
                stopped.add(session.stopped());
              });
      result[0] =
          returned.success()
              + " "
              + returned.value().sheets().stream()
                  .map(s -> s.name() + " " + s.firstRow() + " " + s.lastRow())
                  .collect(Collectors.toList());
    } catch (IllegalStateException interrupted) {
      thrown[0] = interrupted;
    }

    assertAll(
        () ->
            assertEquals(
                Arrays.asList("{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", ROWS),
                spy.lines()),
        () -> assertEquals(null, result[0], "the result of the Writer's method"),
        () -> assertEquals(Collections.<Object>singletonList(failure), caught),
        () ->
            assertEquals(
                Arrays.asList(describedInterrupt(), describedInterrupt(), describedInterrupt()),
                later.stream().map(this::described).collect(Collectors.toList())),
        () -> assertEquals(describedInterrupt(), described(thrown[0])),
        () -> assertEquals(Collections.<Object>singletonList(true), stopped),
        () -> assertEquals(Collections.<Integer>emptyList(), iterators),
        () -> assertEquals(Arrays.asList("bytes", "send", "send", "close"), spy.calls));
  }

  // A line over 64 KiB is sent by the op method itself, not by a later call of stopped().
  @Test
  void whenTheSendInsideAnOpMethodThrowsNoLineIsSentAgainAndTheWritersMethodThrows() {
    String text = String.join("", Collections.nCopies(30_000, "x"));
    Map<String, Object> rows =
        map(
            "op",
            "rows",
            "sheet",
            "S",
            "rows",
            Collections.singletonList(map("cells", Arrays.asList(text, text, text))));
    List<Object> caught = new ArrayList<>();
    List<Throwable> later = new ArrayList<>();
    Throwable[] thrown = new Throwable[1];

    try {
      writer.createBytes(
          session -> {
            session.addSheet("S");
            session.stopped();
            throwAfterTheNextSend();
            caught.add(assertThrows(OutOfMemoryError.class, () -> session.rawOp(rows)));
            later.add(thrownBy(() -> session.addSheet("T")));
          });
    } catch (IllegalStateException interrupted) {
      thrown[0] = interrupted;
    }

    String line =
        "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[{\"cells\":[\""
            + text
            + "\",\""
            + text
            + "\",\""
            + text
            + "\"]}]}";
    assertAll(
        () ->
            assertEquals(
                Arrays.asList("{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", line),
                spy.lines()),
        () -> assertEquals(Collections.<Object>singletonList(failure), caught),
        () ->
            assertEquals(
                Collections.singletonList(describedInterrupt()),
                later.stream().map(this::described).collect(Collectors.toList())),
        () -> assertEquals(describedInterrupt(), described(thrown[0])),
        () -> assertEquals(Arrays.asList("bytes", "send", "send", "close"), spy.calls));
  }

  @Test
  void whenBuildDoesNotCatchTheErrorTheWritersMethodThrowsTheSameError() {
    OutOfMemoryError thrown =
        assertThrows(
            OutOfMemoryError.class,
            () ->
                writer.createBytes(
                    session -> {
                      holdOneRow(session);
                      throwAfterTheNextSend();
                      session.stopped();
                    }));

    assertSame(failure, thrown);
    assertEquals(Arrays.asList("bytes", "send", "send", "close"), spy.calls);
  }

  @Test
  void anErrorThatTheCallersIteratorThrowsDoesNotInterruptTheSession() {
    Iterable<Object[]> failing =
        () ->
            new Iterator<Object[]>() {
              @Override
              public boolean hasNext() {
                return true;
              }

              @Override
              public Object[] next() {
                throw failure;
              }
            };

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              assertSame(
                  failure, assertThrows(OutOfMemoryError.class, () -> session.rows("S", failing)));
              session.addSheet("T");
            });

    assertSaved(
        result,
        Arrays.asList(sheet("S", true, null, null, null), sheet("T", true, null, null, null)),
        1,
        0);
  }

  @Test
  void anInterruptedSessionUsedAfterBuildReturnedSaysThatTheSessionHasEnded() {
    List<WriteSession> kept = new ArrayList<>();
    assertThrows(
        IllegalStateException.class,
        () ->
            writer.createBytes(
                session -> {
                  kept.add(session);
                  holdOneRow(session);
                  throwAfterTheNextSend();
                  assertThrows(OutOfMemoryError.class, session::stopped);
                }));
    WriteSession session = kept.get(0);

    assertEquals(
        Arrays.asList(ENDED, ENDED),
        Arrays.asList(
            assertThrows(IllegalStateException.class, () -> session.addSheet("T")).getMessage(),
            assertThrows(IllegalStateException.class, session::stopped).getMessage()));
  }

  // Sends the sheet S, then writes a row that the SDK holds.
  private void holdOneRow(WriteSession session) {
    session.addSheet("S");
    session.stopped();
    session.rawOp(
        map(
            "op",
            "rows",
            "sheet",
            "S",
            "rows",
            Collections.singletonList(map("cells", Collections.singletonList("a")))));
  }

  private void throwAfterTheNextSend() {
    spy.after.put(
        "send",
        () -> {
          spy.after.remove("send");
          throw failure;
        });
  }

  private static Throwable thrownBy(Runnable call) {
    try {
      call.run();
      return null;
    } catch (RuntimeException thrown) {
      return thrown;
    }
  }

  private List<Object> describedInterrupt() {
    return Arrays.<Object>asList(IllegalStateException.class, INTERRUPTED, failure);
  }

  private List<Object> described(Throwable thrown) {
    return thrown == null
        ? null
        : Arrays.<Object>asList(thrown.getClass(), thrown.getMessage(), thrown.getCause());
  }
}
