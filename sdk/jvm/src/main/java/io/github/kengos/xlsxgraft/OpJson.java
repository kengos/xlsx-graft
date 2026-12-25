// One op as a line of NDJSON.

package io.github.kengos.xlsxgraft;

import java.util.Map;

final class OpJson {

  private OpJson() {}

  /**
   * The JSON of {@code op} as UTF-8, with no line break (JsonWriter writes a line break in a string
   * as an escape); the four bytes of the JSON text {@code null} for a null op.
   *
   * @throws IllegalArgumentException the op holds what JSON cannot write, or text that cannot be
   *     encoded as UTF-8
   */
  static byte[] line(Map<String, ?> op) {
    byte[] line = Capi.utf8(JsonWriter.write(op));
    if (line == null) {
      throw new IllegalArgumentException(
          "the op, a rule or the font name holds text that cannot be encoded as UTF-8"
              + " (an unpaired surrogate)");
    }
    return line;
  }
}
