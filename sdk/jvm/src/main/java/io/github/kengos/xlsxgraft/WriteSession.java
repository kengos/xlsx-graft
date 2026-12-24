package io.github.kengos.xlsxgraft;

import java.util.Map;

/**
 * The session a {@link Writer} gives its {@link WriteBuild}, on which the function writes the ops.
 *
 * <p>It is for use inside the {@code WriteBuild} only: used after the function returned, each
 * method throws {@link IllegalStateException}. An op written after the engine ended the session
 * (see {@link #stopped()}) is not sent.
 */
public final class WriteSession {

  private final WriteHandle handle;

  WriteSession(WriteHandle handle) {
    this.handle = handle;
  }

  /**
   * Writes one op as one line, with the op name and the keys as the engine names them; the keys are
   * not changed. The line is sent to the engine once 64 KiB of lines are held, when {@link
   * #stopped()} is called, or when the {@code WriteBuild} returns.
   *
   * <p>A value is a Map, a List, a String, a Boolean, null or a number, as for {@link
   * Verifier#Verifier(Map, String)}; a {@link java.math.BigDecimal} or {@link java.math.BigInteger}
   * is written as a JSON number. In a cell, the engine reads a number with a fraction, or an
   * integer outside the range of a signed or unsigned 64-bit integer, as a floating-point number,
   * which can round it, and refuses any other integer whose absolute value is past 2^53. So write
   * an amount of money or a long identifier as a tagged cell with the key {@code string}.
   *
   * @param op the op, such as {@code {"op":"addSheet","name":"Sheet1"}}; null is sent as {@code
   *     null}, which the engine refuses
   * @throws IllegalArgumentException the op holds what JSON cannot write (NaN, an infinity, a value
   *     of another type, a string holding an unpaired surrogate, a Map key that is not a String, or
   *     nesting that is too deep)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void rawOp(Map<String, ?> op) {
    int number = handle.nextNumber();
    handle.line(OpJson.line(op), number);
  }

  /**
   * Sends the ops written so far to the engine, then returns whether the engine has ended the
   * session. The engine ends a session at its first op that is not valid or is refused, when the
   * host or the engine fails (an input file that cannot be read, for example), or when the input,
   * or a part of it that an op needs, cannot be read because of what it holds, and the result of
   * the {@link Writer}'s method says why. Calling this does not change that result.
   *
   * @return whether the engine has ended the session
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public boolean stopped() {
    return handle.stopped();
  }
}
