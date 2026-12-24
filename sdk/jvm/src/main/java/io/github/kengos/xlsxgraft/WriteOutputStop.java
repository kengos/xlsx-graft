package io.github.kengos.xlsxgraft;

/** Where the engine stopped a write session, {@link WriteOutput#stop()}. */
public final class WriteOutputStop {

  private final int call;
  private final Integer item;

  WriteOutputStop(int call, Integer item) {
    this.call = call;
    this.item = item;
  }

  /**
   * Which call of the op methods of the {@link WriteSession} wrote the op the session stopped at,
   * counted from 0.
   *
   * @return the number of the call
   */
  public int call() {
    return call;
  }

  /**
   * Which element of the rows given to a row method the session stopped at, counted from 0.
   *
   * @return the number of the element; null when the call is not one of a row method, or the
   *     diagnostic points to no element of the rows
   */
  public Integer item() {
    return item;
  }
}
