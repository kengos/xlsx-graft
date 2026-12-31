// Why the last call on the operating system's thread that returned XLSX_GRAFT_ERR_IO failed:
// xlsx_graft_error_message says it in one short line, and xlsx_graft_error_detail has the whole of
// that line when it is cut.
//
// Both are the thread's, so `read` is called right after the call that failed, in the same method,
// with nothing between that could block: a virtual thread that blocks may come back on another OS
// thread (on a java.util.concurrent lock since Java 21, on a monitor since Java 24). So the two are
// called as Functions resolved beforehand, not through the binding's proxy (whose method lookup
// locks), into memory allocated when this is made, before the call (an allocation registers with
// JNA's Cleaner, which locks). Loading a class the first time is the one wait left.
//
// Thread safety is the caller's: nothing here locks.

package io.github.kengos.xlsxgraft;

import com.sun.jna.Function;
import com.sun.jna.Memory;
import com.sun.jna.Native;
import com.sun.jna.Pointer;

final class FailureReason {

  private static final int PAIR = Native.POINTER_SIZE + Native.SIZE_T_SIZE;

  private final Function errorMessage;
  private final Function errorDetail;

  // Where the two write, each a pointer then a length.
  private final Memory lent = new Memory(2L * PAIR);
  private final Pointer messageLength = lent.share(Native.POINTER_SIZE);
  private final Pointer detailAddress = lent.share(PAIR);
  private final Pointer detailLength = lent.share(PAIR + Native.POINTER_SIZE);

  private String message;
  private String detail;

  FailureReason(Library library) {
    this(library.function("xlsx_graft_error_message"), library.function("xlsx_graft_error_detail"));
  }

  FailureReason(Function errorMessage, Function errorDetail) {
    this.errorMessage = errorMessage;
    this.errorDetail = errorDetail;
  }

  /** Reads the message and the detail of the thread's last failure, and copies them out. */
  void read() {
    int said = errorMessage.invokeInt(new Object[] {lent, messageLength});
    int whole = errorDetail.invokeInt(new Object[] {detailAddress, detailLength});
    message = copied(said, lent, messageLength);
    detail = copied(whole, detailAddress, detailLength);
  }

  /** The message {@link #read} read; null when the library lent none. */
  String message() {
    return message;
  }

  /** The detail {@link #read} read; null when there is none. */
  String detail() {
    return detail;
  }

  private static String copied(int status, Pointer address, Pointer length) {
    long size = status == StatusDiagnostic.OK ? Capi.sizeT(length, 0) : 0;
    return size == 0 ? null : Capi.text(address.getPointer(0), size);
  }
}
