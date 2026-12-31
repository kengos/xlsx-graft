// What WriteHandle sends, when, and what it keeps, over the real engine; WriteSpy records the
// calls and replaces statuses.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.jna.Pointer;
import com.sun.jna.ptr.PointerByReference;
import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

class WriteHandleTest {

  private static final byte[] CREATE = utf8("{\"op\":\"create\"}");
  private static final byte[] SAVE = utf8("{\"op\":\"save\"}");
  private static final byte[] OPTIONS = utf8("{\"policy\":null}");

  private final WriteSpy spy = new WriteSpy();

  @Test
  void theLinesAreSentOnceTheyHoldSixtyFourKibibytes() {
    try (WriteHandle handle = started()) {
      // The create line and its line break are 16 bytes; this line and its line break bring the
      // held bytes to 65,535.
      handle.line(padded("{\"op\":\"addSheet\",\"name\":\"A\"}", 65_535 - 16 - 1), 0);
      assertTrue(spy.chunks.isEmpty());

      handle.line(new byte[0], 1);

      assertEquals(1, spy.chunks.size());
      assertEquals(65_536, spy.chunks.get(0).length());
    }
  }

  @Test
  void nothingIsSentAfterTheEngineEndedTheSession() {
    try (WriteHandle handle = started()) {
      handle.line(utf8("{\"op\":\"addSheet\"}"), 0);
      assertTrue(handle.stopped());

      handle.line(utf8("{\"op\":\"addSheet\",\"name\":\"A\"}"), 1);
      assertTrue(handle.stopped());
      WriteHandle.Finished finished = handle.finish(SAVE);

      assertEquals(Arrays.asList("{\"op\":\"create\"}\n{\"op\":\"addSheet\"}\n"), spy.chunks);
      assertEquals(0, finished.status);
    }
  }

  @Test
  void callNumbersAreKeptOnlyForTheLinesOfTheChunkTheEngineEndedTheSessionIn() {
    try (WriteHandle handle = started()) {
      // Chunk 1: the create line (line 1) and one long line of call 0 (line 2).
      handle.line(padded("{\"op\":\"addSheet\",\"name\":\"A\"}", 65_536), 0);
      // Chunk 2: one long line of call 1 (line 3).
      handle.line(padded("{\"op\":\"addSheet\",\"name\":\"B\"}", 65_536), 1);
      // Chunk 3: the lines 4 to 6, of the calls 2 to 4; line 5 ends the session.
      handle.line(utf8("{\"op\":\"addSheet\",\"name\":\"C\"}"), 2);
      handle.line(utf8("{\"op\":\"addSheet\"}"), 3);
      handle.line(utf8("{\"op\":\"addSheet\",\"name\":\"D\"}"), 4);
      WriteHandle.Finished finished = handle.finish(SAVE);

      assertEquals(3, spy.chunks.size());
      assertEquals(
          Arrays.asList(null, null, null, null, 2, 3, 4, null),
          Arrays.asList(
              finished.callAt(0),
              finished.callAt(1),
              finished.callAt(2),
              finished.callAt(3),
              finished.callAt(4),
              finished.callAt(5),
              finished.callAt(6),
              finished.callAt(7)));
    }
  }

  @Test
  void noCallNumberIsKeptWhenTheEngineDidNotEndTheSession() {
    try (WriteHandle handle = started()) {
      handle.line(utf8("{\"op\":\"addSheet\",\"name\":\"A\"}"), 0);

      WriteHandle.Finished finished = handle.finish(SAVE);

      assertEquals(0, finished.status);
      assertNull(finished.callAt(1));
      assertNull(finished.callAt(2));
      assertNull(finished.callAt(3));
    }
  }

  @Test
  void aLineOfTheSdkHasNoCallNumberAndTheCallsAreCountedFromZero() {
    try (WriteHandle handle = started()) {
      assertEquals(0, handle.nextNumber());
      assertEquals(1, handle.nextNumber());
      handle.line(utf8("{\"op\":\"addSheet\"}"), 1);

      WriteHandle.Finished finished = handle.finish(SAVE);

      assertNull(finished.callAt(1));
      assertEquals(Integer.valueOf(1), finished.callAt(2));
    }
  }

  @Test
  void theFirstElementOfALineIsKeptWithItsCallNumber() {
    try (WriteHandle handle = started()) {
      // Chunk 1: the create line (line 1) and one long line of call 0 (line 2).
      handle.line(padded("{\"op\":\"addSheet\",\"name\":\"A\"}", 65_536), 0, 7);
      // Chunk 2: the lines 3 to 5; line 4 ends the session.
      handle.line(utf8("{\"op\":\"addSheet\",\"name\":\"B\"}"), 1, 20);
      handle.line(utf8("{\"op\":\"addSheet\"}"), 2);
      handle.line(utf8("{\"op\":\"addSheet\",\"name\":\"C\"}"), 3, 30);
      WriteHandle.Finished finished = handle.finish(SAVE);

      assertEquals(
          Arrays.asList(null, null, 20, null, 30, null),
          Arrays.asList(
              finished.firstItemAt(1),
              finished.firstItemAt(2),
              finished.firstItemAt(3),
              finished.firstItemAt(4),
              finished.firstItemAt(5),
              finished.firstItemAt(6)));
      assertEquals(Integer.valueOf(1), finished.callAt(3));
    }
  }

  @Test
  void theFirstStatusThatIsNotOkAtTheFinishIsGivenWithNoJsonAndNoWorkbook() {
    for (String function : new String[] {"finish", "result", "workbook"}) {
      WriteSpy failing = new WriteSpy();
      failing.statuses.put(function, 2);
      try (WriteHandle handle = started(failing)) {
        WriteHandle.Finished finished = handle.finish(SAVE);

        assertEquals(2, finished.status, function);
        assertNull(finished.json, function);
        assertNull(finished.workbook, function);
        assertEquals(function, failing.calls.get(failing.calls.size() - 1));
      }
    }
  }

  @Test
  void theSecondCloseDoesNothingAndAClosedOrFinishedHandleTakesNoCall() {
    WriteHandle closed = started();
    closed.close();
    closed.close();
    try (WriteHandle finished = started()) {
      finished.finish(SAVE);

      for (WriteHandle handle : Arrays.asList(closed, finished)) {
        assertThrows(IllegalStateException.class, handle::nextNumber);
        assertThrows(IllegalStateException.class, () -> handle.line(SAVE, 0));
        assertThrows(IllegalStateException.class, handle::stopped);
        assertThrows(IllegalStateException.class, () -> handle.finish(SAVE));
      }
    }
    assertEquals(2, spy.calls.stream().filter("close"::equals).count());
  }

  @Test
  void aCloseThatThrewIsNotCalledAgainByASecondClose() {
    WriteHandle handle = started();
    IllegalStateException closing = new IllegalStateException("close");
    spy.before.put(
        "close",
        () -> {
          throw closing;
        });

    IllegalStateException thrown = assertThrows(IllegalStateException.class, handle::close);
    handle.close();

    assertSame(closing, thrown);
    assertEquals(Arrays.asList("bytes", "close"), spy.calls);
  }

  @Test
  void aHandleWrittenForAStatusThatIsNotOkIsNotUsedOrClosed() {
    List<String> called = new ArrayList<>();
    XlsxGraftLibrary api =
        (XlsxGraftLibrary)
            Proxy.newProxyInstance(
                XlsxGraftLibrary.class.getClassLoader(),
                new Class<?>[] {XlsxGraftLibrary.class},
                (proxy, method, args) -> {
                  called.add(method.getName());
                  ((PointerByReference) args[args.length - 1]).setValue(new Pointer(8));
                  return 2;
                });
    WriteCall call =
        new WriteCall(
            api,
            WriteSpy.LIBRARY.function("xlsx_graft_error_message"),
            WriteSpy.LIBRARY.function("xlsx_graft_error_detail"));

    try (WriteHandle handle = new WriteHandle(call, CREATE)) {
      WriteCall.Started path = handle.startPath(new byte[0], utf8("/a"), OPTIONS);
      WriteCall.Started bytes = handle.startBytes(new byte[0], OPTIONS);

      assertEquals(2, path.status);
      assertNull(path.message);
      assertEquals(2, bytes.status);
    }
    assertEquals(Arrays.asList("xlsx_graft_write_path", "xlsx_graft_write_bytes"), called);
  }

  @Test
  void theFinishedWorkbookOfASessionInMemoryStaysReadableAfterTheClose() {
    WriteHandle.Finished finished;
    try (WriteHandle handle = started()) {
      handle.line(utf8("{\"op\":\"addSheet\",\"name\":\"A\"}"), 0);
      finished = handle.finish(SAVE);
    }

    assertArrayEquals(new byte[] {'P', 'K'}, Arrays.copyOf(finished.workbook, 2));
    assertFalse(finished.json.length == 0);
  }

  private WriteHandle started() {
    return started(spy);
  }

  private static WriteHandle started(WriteSpy spy) {
    WriteHandle handle = new WriteHandle(spy.call(), CREATE);
    assertEquals(0, handle.startBytes(new byte[0], OPTIONS).status);
    return handle;
  }

  private static byte[] utf8(String text) {
    return text.getBytes(StandardCharsets.UTF_8);
  }

  // `json` followed by spaces, `length` bytes in all.
  private static byte[] padded(String json, int length) {
    byte[] line = Arrays.copyOf(utf8(json), length);
    Arrays.fill(line, json.length(), length, (byte) ' ');
    return line;
  }
}
