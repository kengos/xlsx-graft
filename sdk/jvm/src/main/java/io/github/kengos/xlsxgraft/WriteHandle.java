// One write session's handle. The handle holds the lines of the session until 64 KiB are held,
// sends them to the engine in one chunk, and records whether the engine has ended the session. It
// keeps the number of the call that wrote each line it holds; after the engine ended the session,
// it keeps only the call numbers of the lines of the chunk in which the engine ended it. So the
// memory the handle uses does not grow with the number of lines sent.
//
// Every method that calls the library or changes what the handle holds runs under the handle's
// lock, since the library takes one call at a time on a handle. There is no finalizer: Writer
// closes the handle.

package io.github.kengos.xlsxgraft;

import com.sun.jna.Pointer;
import com.sun.jna.ptr.PointerByReference;
import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

final class WriteHandle implements AutoCloseable {

  private static final int CHUNK_BYTES = 64 << 10;

  private final WriteCall call;
  private final Object lock = new Object();

  // The slot the library writes the handle into.
  private final PointerByReference slot = new PointerByReference();

  // The lines not sent yet, and the number of the call that wrote each (null for a line the SDK
  // wrote itself: create, open and save).
  private ByteArrayOutputStream held = new ByteArrayOutputStream();
  private List<Integer> numbers = new ArrayList<>();

  // How many lines the engine took.
  private int sent;

  // The call numbers of the lines of the chunk the engine ended the session in, and the line number
  // (from 1) of that chunk's first line.
  private List<Integer> endedNumbers = Collections.emptyList();
  private int endedFrom;

  private int calls;
  private boolean stopped;
  private boolean finished;
  private boolean closed;

  /** Holds {@code first}, the {@code create} or {@code open} line, without a line break. */
  WriteHandle(WriteCall call, byte[] first) {
    this.call = call;
    hold(first, null);
  }

  /** Makes a handle that writes a file, as {@link WriteCall#path}. */
  WriteCall.Started startPath(byte[] input, byte[] output, byte[] options) {
    synchronized (lock) {
      return kept(call.path(input, output, options, slot));
    }
  }

  /** Makes a handle of a session in memory, as {@link WriteCall#bytes}. */
  WriteCall.Started startBytes(byte[] data, byte[] options) {
    synchronized (lock) {
      return kept(call.bytes(data, options, slot));
    }
  }

  // Only OK writes the handle (engine/capi/include/xlsx_graft.h); the SDK empties the slot for any
  // other status rather than rely on that.
  private WriteCall.Started kept(WriteCall.Started started) {
    if (started.status != StatusDiagnostic.OK) {
      slot.setValue(null);
    }
    return started;
  }

  /**
   * The number of the next call of the session's op methods, counted from 0.
   *
   * @throws IllegalStateException the handle is closed, or {@link #finish} was called
   */
  int nextNumber() {
    synchronized (lock) {
      checkOpen();
      return calls++;
    }
  }

  /**
   * Holds {@code json}, a line written by the op method call numbered {@code number}, and sends the
   * lines held when they are 64 KiB or more. Does nothing when the engine has ended the session.
   *
   * @throws IllegalStateException the handle is closed, or {@link #finish} was called
   */
  void line(byte[] json, Integer number) {
    synchronized (lock) {
      checkOpen();
      if (stopped) {
        return;
      }
      hold(json, number);
      if (held.size() >= CHUNK_BYTES) {
        flush();
      }
    }
  }

  /**
   * Whether the engine has ended the session; sends the lines held first.
   *
   * @throws IllegalStateException the handle is closed, or {@link #finish} was called
   */
  boolean stopped() {
    synchronized (lock) {
      checkOpen();
      flush();
      return stopped;
    }
  }

  /**
   * Sends the {@code save} line and what is held, ends the session's ops and copies out the result
   * and the workbook. A session the engine ended before gets no {@code save} line.
   *
   * @throws IllegalStateException the handle is closed, or this method was called before
   */
  Finished finish(byte[] save) {
    synchronized (lock) {
      checkOpen();
      finished = true;
      if (!stopped) {
        hold(save, null);
      }
      flush();
      Pointer handle = slot.getValue();
      int status = call.finish(handle);
      if (status != StatusDiagnostic.OK) {
        return ended(status, null, null);
      }
      WriteCall.Lent result = call.result(handle);
      if (result.status != StatusDiagnostic.OK) {
        return ended(result.status, null, null);
      }
      WriteCall.Lent workbook = call.workbook(handle);
      if (workbook.status != StatusDiagnostic.OK) {
        return ended(workbook.status, null, null);
      }
      return ended(StatusDiagnostic.OK, result.bytes, workbook.bytes);
    }
  }

  private Finished ended(int status, byte[] json, byte[] workbook) {
    return new Finished(status, json, workbook, endedFrom, endedNumbers);
  }

  /**
   * Closes the handle; one closed before {@link #finish} saves nothing. A second call does nothing.
   */
  @Override
  public void close() {
    synchronized (lock) {
      if (closed) {
        return;
      }
      closed = true;
      // The slot is emptied before the call, so an exception leaves the handle unclosed at worst
      // and never closes it twice.
      Pointer handle = slot.getValue();
      slot.setValue(null);
      if (handle != null) {
        call.close(handle);
      }
    }
  }

  private void checkOpen() {
    if (closed || finished) {
      throw new IllegalStateException(
          "the write session has ended: use it inside build, and check whether build started"
              + " asynchronous work and returned without waiting for it");
    }
  }

  private void hold(byte[] json, Integer number) {
    held.write(json, 0, json.length);
    held.write('\n');
    numbers.add(number);
  }

  // Sends the lines held, if any. A status that is not OK (WRITE_ENDED, PANIC or NULL_ARG) means
  // no more is sent.
  private void flush() {
    if (held.size() == 0) {
      return;
    }
    if (call.send(slot.getValue(), held.toByteArray()) == StatusDiagnostic.OK) {
      sent += numbers.size();
    } else {
      stopped = true;
      endedNumbers = numbers;
      endedFrom = sent + 1;
    }
    // A new buffer, so that the memory of a long line is not kept.
    held = new ByteArrayOutputStream();
    numbers = new ArrayList<>();
  }

  /**
   * What {@link WriteHandle#finish} copied out, which stays readable after the handle is closed.
   */
  static final class Finished {

    /** OK, or the status of the first call that was not OK. */
    final int status;

    /** The result's JSON; null when the status is not OK. */
    final byte[] json;

    /** The workbook of a session in memory that is ok; else null. */
    final byte[] workbook;

    private final int endedFrom;
    private final List<Integer> endedNumbers;

    Finished(int status, byte[] json, byte[] workbook, int endedFrom, List<Integer> endedNumbers) {
      this.status = status;
      this.json = json;
      this.workbook = workbook;
      this.endedFrom = endedFrom;
      this.endedNumbers = endedNumbers;
    }

    /**
     * The number of the call that wrote {@code line}, a line number an engine's diagnostic gives
     * (from 1), when it is a line of the chunk the engine ended the session in and a call wrote it;
     * else null.
     */
    Integer callAt(int line) {
      int index = line - endedFrom;
      return index >= 0 && index < endedNumbers.size() ? endedNumbers.get(index) : null;
    }
  }
}
