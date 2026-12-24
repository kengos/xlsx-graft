package io.github.kengos.xlsxgraft;

/** One sheet of the workbook a write session wrote, an element of {@link WriteOutput#sheets()}. */
public final class WriteOutputSheet {

  private final String name;
  private final boolean added;
  private final Integer firstRow;
  private final Integer lastRow;
  private final String rowsOp;

  WriteOutputSheet(String name, boolean added, Integer firstRow, Integer lastRow, String rowsOp) {
    this.name = name;
    this.added = added;
    this.firstRow = firstRow;
    this.lastRow = lastRow;
    this.rowsOp = rowsOp;
  }

  /**
   * The sheet's name.
   *
   * @return the name
   */
  public String name() {
    return name;
  }

  /**
   * Whether the session added the sheet.
   *
   * @return true for an added sheet
   */
  public boolean added() {
    return added;
  }

  /**
   * The number of the first row, with a cell or a height, that the session wrote to the sheet. For
   * a sheet the workbook had, only the rows of {@code appendRows} and {@code replaceRows} ops
   * count, not those of {@code cell} and {@code rowHeight} ops.
   *
   * @return the number, or null when no such row was written
   */
  public Integer firstRow() {
    return firstRow;
  }

  /**
   * The number of the last row, with a cell or a height, that the session wrote to the sheet. For a
   * sheet the workbook had, only the rows of {@code appendRows} and {@code replaceRows} ops count,
   * not those of {@code cell} and {@code rowHeight} ops.
   *
   * @return the number, or null when no such row was written
   */
  public Integer lastRow() {
    return lastRow;
  }

  /**
   * The op, {@code appendRows} or {@code replaceRows}, that named a sheet the workbook had, also
   * when it wrote no row.
   *
   * @return {@code "appendRows"} or {@code "replaceRows"}; null for a sheet the session added and
   *     for a sheet neither op named
   */
  public String rowsOp() {
    return rowsOp;
  }
}
