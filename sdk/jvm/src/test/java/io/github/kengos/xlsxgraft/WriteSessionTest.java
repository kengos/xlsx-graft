// WriteSession over a WriteHandle, with the spy library: the number each call gets, and a call
// made while the finish of the handle runs.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.lang.management.ManagementFactory;
import java.lang.management.ThreadInfo;
import java.lang.management.ThreadMXBean;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;

class WriteSessionTest {

  private static final byte[] SAVE = "{\"op\":\"save\"}".getBytes(StandardCharsets.UTF_8);
  private static final String ENDED =
      "the write session has ended: use it inside build, and check whether build started"
          + " asynchronous work and returned without waiting for it";

  private final WriteSpy spy = new WriteSpy();

  @Test
  void eachRawOpIsOneCallNumberedFromZero() {
    try (WriteHandle handle = started()) {
      WriteSession session = new WriteSession(handle, 65_536);
      session.rawOp(addSheet("A"));
      session.rawOp(Collections.singletonMap("op", "addSheet"));
      WriteHandle.Finished finished = handle.finish(SAVE);

      // Line 1 is the create line, so the rawOp calls wrote the lines 2 and 3.
      assertEquals(Arrays.asList(0, 1), Arrays.asList(finished.callAt(2), finished.callAt(3)));
    }
  }

  @Test
  void aRawOpThatThrewIllegalArgumentIsCountedAsACall() {
    try (WriteHandle handle = started()) {
      WriteSession session = new WriteSession(handle, 65_536);
      assertThrows(
          IllegalArgumentException.class,
          () -> session.rawOp(Collections.singletonMap("n", Double.NaN)));
      session.rawOp(Collections.singletonMap("op", "addSheet"));
      WriteHandle.Finished finished = handle.finish(SAVE);

      assertEquals(Integer.valueOf(1), finished.callAt(2));
    }
  }

  // The handle is not closed when the threads are joined, so the exception they get comes from the
  // finish alone.
  @Test
  @Timeout(value = 20, unit = TimeUnit.SECONDS, threadMode = Timeout.ThreadMode.SEPARATE_THREAD)
  void aCallFromAnotherThreadDuringTheFinishWaitsAndThenThrowsIllegalState()
      throws InterruptedException {
    try (WriteHandle handle = started()) {
      WriteSession session = new WriteSession(handle, 65_536);
      List<String> thrown = Collections.synchronizedList(new ArrayList<String>());
      Thread rawOp = call(() -> session.rawOp(addSheet("A")), thrown);
      Thread stopped = call(session::stopped, thrown);
      spy.before.put(
          "finish",
          () -> {
            startAndAwaitBlocked(rawOp);
            startAndAwaitBlocked(stopped);
          });

      handle.finish(SAVE);
      rawOp.join();
      stopped.join();

      assertEquals(Arrays.asList(ENDED, ENDED), thrown);
    }
  }

  private static Thread call(Runnable call, List<String> thrown) {
    return new Thread(
        () -> {
          try {
            call.run();
          } catch (IllegalStateException ended) {
            thrown.add(ended.getMessage());
          }
        });
  }

  // Returns once the thread waits for a lock that the current thread holds (the handle's lock,
  // inside the finish). A thread may also be BLOCKED for a moment on another lock, such as that of
  // a class being loaded, so the state alone does not show it. Fails when the thread ends instead.
  private static void startAndAwaitBlocked(Thread thread) {
    ThreadMXBean threads = ManagementFactory.getThreadMXBean();
    long holder = Thread.currentThread().getId();
    thread.start();
    ThreadInfo info = threads.getThreadInfo(thread.getId());
    while (thread.getState() != Thread.State.TERMINATED
        && (info == null || info.getLockOwnerId() != holder)) {
      Thread.yield();
      info = threads.getThreadInfo(thread.getId());
    }
    assertEquals(Thread.State.BLOCKED, thread.getState());
  }

  private WriteHandle started() {
    WriteHandle handle =
        new WriteHandle(spy.call(), "{\"op\":\"create\"}".getBytes(StandardCharsets.UTF_8));
    assertEquals(
        0,
        handle.startBytes(new byte[0], "{\"policy\":null}".getBytes(StandardCharsets.UTF_8))
            .status);
    return handle;
  }

  private static Map<String, Object> addSheet(String name) {
    Map<String, Object> op = new LinkedHashMap<>();
    op.put("op", "addSheet");
    op.put("name", name);
    return op;
  }
}
