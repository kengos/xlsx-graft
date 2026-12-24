// The C ABI's write functions, over the engine library.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.jna.ptr.PointerByReference;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class WriteCallTest {

  private static final byte[] OPTIONS = utf8("{\"policy\":null}");
  private static final byte[] OPS =
      utf8("{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"A\"}\n{\"op\":\"save\"}\n");

  private final WriteCall call = new WriteCall(WriteSpy.LIBRARY);

  @TempDir Path dir;

  @Test
  void aSessionInMemoryGivesItsResultAndItsWorkbook() {
    PointerByReference slot = new PointerByReference();

    WriteCall.Started started = call.bytes(new byte[0], OPTIONS, slot);
    int sent = call.send(slot.getValue(), OPS);
    int pending = call.result(slot.getValue()).status;
    int finished = call.finish(slot.getValue());
    WriteCall.Lent result = call.result(slot.getValue());
    WriteCall.Lent workbook = call.workbook(slot.getValue());
    int closed = call.close(slot.getValue());

    assertEquals(0, started.status);
    assertNull(started.message);
    assertEquals(Arrays.asList(0, 13, 0, 0), Arrays.asList(sent, pending, finished, closed));
    assertTrue(new String(result.bytes, StandardCharsets.UTF_8).startsWith("{\"ok\":true"));
    assertEquals(0, workbook.status);
    assertArrayEquals(new byte[] {'P', 'K'}, Arrays.copyOf(workbook.bytes, 2));
  }

  @Test
  void aSessionOverAFileWritesItAndGivesNoWorkbook() {
    Path output = dir.resolve("out.xlsx");
    PointerByReference slot = new PointerByReference();

    WriteCall.Started started = call.path(new byte[0], utf8(output.toString()), OPTIONS, slot);
    call.send(slot.getValue(), OPS);
    call.finish(slot.getValue());
    WriteCall.Lent workbook = call.workbook(slot.getValue());
    call.close(slot.getValue());

    assertEquals(0, started.status);
    assertEquals(0, workbook.status);
    assertNull(workbook.bytes);
    assertTrue(Files.exists(output));
  }

  @Test
  void theSendThatEndsTheSessionAndTheNextSendReturnWriteEnded() {
    PointerByReference slot = new PointerByReference();
    call.bytes(new byte[0], OPTIONS, slot);

    int first = call.send(slot.getValue(), utf8("{\"op\":\"create\"}\n{}\n"));
    int second = call.send(slot.getValue(), OPS);
    call.close(slot.getValue());

    assertEquals(Arrays.asList(12, 12), Arrays.asList(first, second));
    assertNotNull(slot.getValue());
  }

  private static byte[] utf8(String text) {
    return text.getBytes(StandardCharsets.UTF_8);
  }
}
