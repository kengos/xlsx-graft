// One write session's handle. The handle holds the lines of the session until 64 KiB are held,
// sends them to the engine in one chunk, and records whether the engine has ended the session. It
// keeps, for each line it holds, the number of the call that wrote the line and, for a line of a
// row method, which element of the rows the line starts at; after the engine ended the session, it
// keeps those only for the lines of the chunk in which the engine ended it. So the memory the
// handle uses does not grow with the number of lines sent.
//
// An Error (such as OutOfMemoryError) can be thrown while the handle holds or sends lines, also
// after the engine took the lines of a send and before the handle removed them. The handle cannot
// tell then what the engine took, so it interrupts the session: nothing is sent after that and the
// session is not saved.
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

  // The lines not sent yet; the number of the call that wrote each (null for a line the SDK wrote
  // itself: create, open and save); and which element of the rows each starts at (null for a line
  // that no row method wrote).
  private ByteArrayOutputStream held = new ByteArrayOutputStream();
  private List<Integer> numbers = new ArrayList<>();
  private List<Integer> firstItems = new ArrayList<>();

  // How many lines the engine took.
  private int sent;

  // For each line of the chunk the engine ended the session in: the number of the call, and which
  // element of the rows the line starts at. endedFrom is the line number (from 1) of that chunk's
  // first line.
  private List<Integer> endedNumbers = Collections.emptyList();
  private List<Integer> endedFirstItems = Collections.emptyList();
  private int endedFrom;

  // True while `change` runs its body, and still true after the body threw. So between two calls of
  // `change` it is true only when the session is interrupted.
  private boolean interrupted;
  // The exception that interrupted the session; null when the session is not interrupted, or when
  // the exception could not be recorded.
  private Throwable cause;

  private int calls;
  private boolean stopped;
  private boolean finished;
  private boolean closed;

  /** Holds {@code first}, the {@code create} or {@code open} line, without a line break. */
  WriteHandle(WriteCall call, byte[] first) {
    this.call = call;
    hold(first, null, null);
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
   * @throws IllegalStateException the handle is closed, {@link #finish} was called, or the session
   *     is interrupted
   */
  int nextNumber() {
    synchronized (lock) {
      checkOpen();
      checkNotInterrupted();
      return calls++;
    }
  }

  /**
   * Holds {@code json}, a line written by the op method call numbered {@code number}, and sends the
   * lines held when they are 64 KiB or more. Does nothing when the engine has ended the session.
   *
   * @throws IllegalStateException as {@link #nextNumber}
   */
  void line(byte[] json, Integer number) {
    line(json, number, null);
  }

  /**
   * As {@link #line(byte[], Integer)}, for a line whose first row is the element {@code firstItem}
   * of the rows given to the call; null for a line that no row method wrote.
   *
   * @throws IllegalStateException as {@link #nextNumber}
   */
  void line(byte[] json, Integer number, Integer firstItem) {
    synchronized (lock) {
      checkOpen();
      checkNotInterrupted();
      if (stopped) {
        return;
      }
      change(
          () -> {
            hold(json, number, firstItem);
            if (held.size() >= CHUNK_BYTES) {
              flush();
            }
          });
    }
  }

  /**
   * Whether the engine has ended the session; sends the lines held first. True, with nothing sent,
   * when the session is interrupted.
   *
   * @throws IllegalStateException the handle is closed, or {@link #finish} was called
   */
  boolean stopped() {
    synchronized (lock) {
      checkOpen();
      if (interrupted) {
        return true;
      }
      change(this::flush);
      return stopped;
    }
  }

  /**
   * Sends the {@code save} line and what is held, ends the session's ops and copies out the result
   * and the workbook. A session the engine ended before gets no {@code save} line.
   *
   * @throws IllegalStateException the handle is closed, this method was called before, or the
   *     session is interrupted
   */
  Finished finish(byte[] save) {
    synchronized (lock) {
      checkOpen();
      checkNotInterrupted();
      finished = true;
      change(
          () -> {
            if (!stopped) {
              hold(save, null, null);
            }
            flush();
          });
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
    return new Finished(status, json, workbook, endedFrom, endedNumbers, endedFirstItems);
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

  private void checkNotInterrupted() {
    if (interrupted) {
      throw new IllegalStateException(
          "an error interrupted the write session while it held or sent an op, so nothing is saved;"
              + " run the whole write again",
          cause);
    }
  }

  // Runs `body`, which changes the lines held. `interrupted` is set to true before `body` runs and
  // to false after `body` returns, so it stays true even when the catch block cannot run.
  private void change(Runnable body) {
    interrupted = true;
    try {
      body.run();
    } catch (Throwable thrown) {
      cause = thrown;
      throw thrown;
    }
    interrupted = false;
  }

  private void hold(byte[] json, Integer number, Integer firstItem) {
    held.write(json, 0, json.length);
    held.write('\n');
    numbers.add(number);
    firstItems.add(firstItem);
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
      endedFirstItems = firstItems;
      endedFrom = sent + 1;
    }
    // A new buffer, so that the memory of a long line is not kept.
    held = new ByteArrayOutputStream();
    numbers = new ArrayList<>();
    firstItems = new ArrayList<>();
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
    private final List<Integer> endedFirstItems;

    Finished(
        int status,
        byte[] json,
        byte[] workbook,
        int endedFrom,
        List<Integer> endedNumbers,
        List<Integer> endedFirstItems) {
      this.status = status;
      this.json = json;
      this.workbook = workbook;
      this.endedFrom = endedFrom;
      this.endedNumbers = endedNumbers;
      this.endedFirstItems = endedFirstItems;
    }

    /**
     * The number of the call that wrote {@code line}, a line number an engine's diagnostic gives
     * (from 1), when it is a line of the chunk the engine ended the session in and a call wrote it;
     * else null.
     */
    Integer callAt(int line) {
      return ofLine(endedNumbers, line);
    }

    /**
     * Which element of the rows the first row of {@code line} is, from 0, when the line is one of
     * the chunk the engine ended the session in and a row method wrote it; else null.
     */
    Integer firstItemAt(int line) {
      return ofLine(endedFirstItems, line);
    }

    private Integer ofLine(List<Integer> ofChunk, int line) {
      int index = line - endedFrom;
      return index >= 0 && index < ofChunk.size() ? ofChunk.get(index) : null;
    }
  }
}
