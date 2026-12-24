package io.github.kengos.xlsxgraft;

/**
 * The count of the cell formats in the styles part of the workbook a write session wrote, {@link
 * WriteOutput#stylesPart()}.
 */
public final class WriteOutputStylesPart {

  private final int cellFormats;
  private final int cellFormatsAdded;

  WriteOutputStylesPart(int cellFormats, int cellFormatsAdded) {
    this.cellFormats = cellFormats;
    this.cellFormatsAdded = cellFormatsAdded;
  }

  /**
   * How many cell formats the styles part has.
   *
   * @return the count
   */
  public int cellFormats() {
    return cellFormats;
  }

  /**
   * {@link #cellFormats()} less the number the workbook had before the session.
   *
   * @return the count added
   */
  public int cellFormatsAdded() {
    return cellFormatsAdded;
  }
}
