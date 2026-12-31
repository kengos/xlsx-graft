// FailureReason over a function that returns a status other than OK, which the engine's two return
// only for a null pointer.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertNull;

import com.sun.jna.Callback;
import com.sun.jna.CallbackReference;
import com.sun.jna.Function;
import com.sun.jna.Memory;
import com.sun.jna.Native;
import com.sun.jna.Pointer;
import org.junit.jupiter.api.Test;

class FailureReasonTest {

  /** The C signature of xlsx_graft_error_message. */
  public interface Lender extends Callback {
    int invoke(Pointer outPtr, Pointer outLen);
  }

  @Test
  void whatAFunctionWritesIsNotReadWhenItsStatusIsNotOk() {
    Memory text = new Memory(1);
    text.setByte(0, (byte) 'x');
    // Writes a text, and says it did not: XLSX_GRAFT_ERR_NULL_ARG.
    Lender refusing =
        (outPtr, outLen) -> {
          outPtr.setPointer(0, text);
          if (Native.SIZE_T_SIZE == 8) {
            outLen.setLong(0, 1);
          } else {
            outLen.setInt(0, 1);
          }
          return 1;
        };
    Function function = Function.getFunction(CallbackReference.getFunctionPointer(refusing));
    FailureReason why = new FailureReason(function, function);

    why.read();

    assertNull(why.message());
    assertNull(why.detail());
  }
}
