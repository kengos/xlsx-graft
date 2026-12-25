package io.github.kengos.xlsxgraft;

/**
 * One sheet of the workbook a write session wrote, an element of {@link WriteOutput#sheets()}, made
 * from one object of the engine's {@code sheets}.
 *
 * <p>{@link #firstRow()} and {@link #lastRow()} are the first and last row with a cell or a height
 * that the session wrote to the sheet, not the extent of the sheet. For a sheet the session added
 * they are the rows of the {@code rows} and {@code cell} ops; for a sheet the workbook had, the
 * rows of {@code appendRows} and {@code replaceRows} ops (the rows that {@code cell} and {@code
 * rowHeight} ops write to such a sheet are not counted). After {@code appendRows} the rows above
 * {@code firstRow()} are still in the sheet, and after {@code appendRows} or {@code replaceRows},
 * {@code lastRow()} is also the last row of the sheet. Both are null when the session wrote no row
 * that is counted.
 *
 * <p>{@link #rowsOp()} is {@code "appendRows"} or {@code "replaceRows"} when one of those ops named
 * a sheet the workbook had (also when it wrote no row), and null for every other sheet. A null
 * {@code rowsOp()} does not mean the sheet is unchanged.
 */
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
   * The number of the first row, with a cell or a height, that the session wrote to the sheet (see
   * the class description).
   *
   * @return the number, or null when the session wrote no row that is counted
   */
  public Integer firstRow() {
    return firstRow;
  }

  /**
   * The number of the last row, with a cell or a height, that the session wrote to the sheet (see
   * the class description).
   *
   * @return the number, or null when the session wrote no row that is counted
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

  @Override
  public String toString() {
    return "WriteOutputSheet[name="
        + name
        + ", added="
        + added
        + ", firstRow="
        + firstRow
        + ", lastRow="
        + lastRow
        + ", rowsOp="
        + rowsOp
        + "]";
  }
}
