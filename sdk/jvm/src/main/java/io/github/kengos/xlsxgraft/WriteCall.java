// The C ABI's write functions (engine/capi/include/xlsx_graft.h, § WRITE). Each method makes one
// call. A handle is written into a PointerByReference the caller owns, made before the call, so a
// handle the library made is kept even when an exception comes between the call and the next line.
// What the handle lends (the result's JSON, the workbook) is copied out before the method returns.
//
// Every input is a byte[] of the caller's own, which JNA passes through JNI for the call (JNI may
// copy or pin it).
//
// xlsx_graft_error_message says why the call that made no handle failed with XLSX_GRAFT_ERR_IO. It
// is read in the same method, right after that call, because the message belongs to the operating
// system thread and a virtual thread that blocks may come back on another one (see ViewCall). So
// the function is resolved beforehand and the memory it writes to is allocated before the call.
//
// A WriteCall holds nothing that changes, so any thread may use one at once. A write handle takes
// one call at a time: WriteHandle holds a lock for that.

package io.github.kengos.xlsxgraft;

import com.sun.jna.Function;
import com.sun.jna.Memory;
import com.sun.jna.Native;
import com.sun.jna.Pointer;
import com.sun.jna.ptr.PointerByReference;

/** The write functions of one engine library. */
final class WriteCall {

  /** The functions this class calls, which the library must export. */
  static final String[] FUNCTIONS = {
    "xlsx_graft_write_path",
    "xlsx_graft_write_bytes",
    "xlsx_graft_write_send",
    "xlsx_graft_write_finish",
    "xlsx_graft_write_result",
    "xlsx_graft_write_workbook",
    "xlsx_graft_write_close",
    "xlsx_graft_error_message",
  };

  private final XlsxGraftLibrary api;
  private final Function errorMessage;

  /**
   * The write functions {@code library} exports.
   *
   * @throws LibraryNotFoundException the library lacks one of them
   */
  WriteCall(Library library) {
    library.require(FUNCTIONS);
    this.api = library.api();
    this.errorMessage = library.function("xlsx_graft_error_message");
  }

  /** The functions of {@code api} and {@code errorMessage}, for a test that gives a Proxy. */
  WriteCall(XlsxGraftLibrary api, Function errorMessage) {
    this.api = api;
    this.errorMessage = errorMessage;
  }

  /**
   * Starts a session that writes the file at {@code output}, UTF-8, over the workbook at {@code
   * input} (empty for none), and writes its handle into {@code slot}.
   */
  Started path(byte[] input, byte[] output, byte[] options, PointerByReference slot) {
    return started(
        () ->
            api.xlsx_graft_write_path(
                input,
                new SizeT(input.length),
                output,
                new SizeT(output.length),
                options,
                new SizeT(options.length),
                slot));
  }

  /**
   * Starts a session in memory over {@code data} (empty for none), and writes its handle into
   * {@code slot}.
   */
  Started bytes(byte[] data, byte[] options, PointerByReference slot) {
    return started(
        () ->
            api.xlsx_graft_write_bytes(
                data, new SizeT(data.length), options, new SizeT(options.length), slot));
  }

  /** Gives the session the next bytes of its ops. */
  int send(Pointer handle, byte[] chunk) {
    return api.xlsx_graft_write_send(handle, chunk, new SizeT(chunk.length));
  }

  /** Ends the ops; the engine saves and verifies the workbook in this call. */
  int finish(Pointer handle) {
    return api.xlsx_graft_write_finish(handle);
  }

  /** The status and the result's JSON. */
  Lent result(Pointer handle) {
    PointerByReference address = new PointerByReference();
    SizeTByReference length = new SizeTByReference();
    return lent(api.xlsx_graft_write_result(handle, address, length), address, length);
  }

  /**
   * The status and the workbook's bytes, which are null for a session that writes a file and for a
   * result that is not ok.
   */
  Lent workbook(Pointer handle) {
    PointerByReference address = new PointerByReference();
    SizeTByReference length = new SizeTByReference();
    return lent(api.xlsx_graft_write_workbook(handle, address, length), address, length);
  }

  /** Closes the handle, which frees what it lent. */
  int close(Pointer handle) {
    return api.xlsx_graft_write_close(handle);
  }

  /** A function that makes a write handle and returns its status. */
  private interface Maker {
    int make();
  }

  private Started started(Maker maker) {
    Memory messageOut = new Memory(Native.POINTER_SIZE + Native.SIZE_T_SIZE);
    Pointer length = messageOut.share(Native.POINTER_SIZE);
    int status = maker.make();
    if (status != StatusDiagnostic.IO) {
      return new Started(status, null);
    }
    int read = errorMessage.invokeInt(new Object[] {messageOut, length});
    return new Started(
        status,
        read == StatusDiagnostic.OK
            ? Capi.text(messageOut.getPointer(0), Capi.sizeT(length, 0))
            : null);
  }

  private static Lent lent(int status, PointerByReference address, SizeTByReference length) {
    Pointer start = address.getValue();
    if (status != StatusDiagnostic.OK || start == null) {
      return new Lent(status, null);
    }
    return new Lent(status, start.getByteArray(0, Math.toIntExact(length.getValue())));
  }

  /** What a function that makes a write handle returned. */
  static final class Started {

    final int status;

    /** The engine's message for IO; null when it could not be read, or for any other status. */
    final String message;

    Started(int status, String message) {
      this.status = status;
      this.message = message;
    }
  }

  /** What {@code xlsx_graft_write_result} or {@code xlsx_graft_write_workbook} returned. */
  static final class Lent {

    final int status;

    /** The bytes, copied out; null for a status other than OK and for a NULL pointer. */
    final byte[] bytes;

    Lent(int status, byte[] bytes) {
      this.status = status;
      this.bytes = bytes;
    }
  }
}
