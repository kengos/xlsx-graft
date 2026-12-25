package io.github.kengos.xlsxgraft;

/**
 * Where the engine stopped a write session, {@link WriteOutput#stop()}.
 *
 * <p>The package adds it to the value of the result, not to the diagnostics, because the {@code
 * line} in the {@link Diagnostic#location()} of a diagnostic is the line of the NDJSON the package
 * sent, not a call on the {@link WriteSession}.
 */
public final class WriteOutputStop {

  private final int call;
  private final Integer item;

  WriteOutputStop(int call, Integer item) {
    this.call = call;
    this.item = item;
  }

  /**
   * Which call of the op methods of the {@link WriteSession} wrote the op the session stopped at,
   * counted from 0 ({@link WriteSession#rawOp} and {@link WriteSession#styleCell(String, String,
   * String) styleCell} included, and a call that threw too).
   *
   * @return the number of the call
   */
  public int call() {
    return call;
  }

  /**
   * Which element of the rows given to a row method the session stopped at, counted from 0 over all
   * the ops the rows were sent as. It is set when the {@code pointer} in the diagnostic's location
   * is {@code /rows/N} or one under it; {@code N} counts from the first row of one op, so it can be
   * smaller than this number.
   *
   * @return the number of the element; null when the call is not one of a row method, or the
   *     diagnostic points to no element of the rows
   */
  public Integer item() {
    return item;
  }

  @Override
  public String toString() {
    return "WriteOutputStop[call=" + call + ", item=" + item + "]";
  }
}
