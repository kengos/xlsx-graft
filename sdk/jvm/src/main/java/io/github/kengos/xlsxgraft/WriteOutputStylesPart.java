package io.github.kengos.xlsxgraft;

/**
 * The count of the cell formats (the {@code xf} elements of {@code cellXfs}) in the styles part
 * ({@code xl/styles.xml}) of the workbook a write session wrote, {@link WriteOutput#stylesPart()}.
 * The numbers are those of the part, not of the {@code style} ops: a style no op used adds nothing,
 * and two styles that are the same cell format add one.
 */
public final class WriteOutputStylesPart {

  private final int cellFormats;
  private final int cellFormatsAdded;

  WriteOutputStylesPart(int cellFormats, int cellFormatsAdded) {
    this.cellFormats = cellFormats;
    this.cellFormatsAdded = cellFormatsAdded;
  }

  /**
   * How many cell formats the styles part has (0 for a workbook with no styles part).
   *
   * @return the count
   */
  public int cellFormats() {
    return cellFormats;
  }

  /**
   * {@link #cellFormats()} less the number the workbook had before the session (for a created
   * workbook, the number the built-in blank workbook has).
   *
   * @return the count added
   */
  public int cellFormatsAdded() {
    return cellFormatsAdded;
  }

  @Override
  public String toString() {
    return "WriteOutputStylesPart[cellFormats="
        + cellFormats
        + ", cellFormatsAdded="
        + cellFormatsAdded
        + "]";
  }
}
